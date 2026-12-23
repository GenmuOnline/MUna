//! The base experience one monster kill proposes to its recipients.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    num::{NonZeroU16, NonZeroU32},
};

use mlua::{Error, FromLua, Function, Lua, MultiValue, Result, Table, Value};

use crate::{
    Limits, ListenerError, Module,
    values::{method, number, plain, seal, seal_list},
};

const EVENT: &str = "on_monster_experience";
const MAX_ROLL: u16 = 32_767;
/// The first `f64` above `u64::MAX`.
const AMOUNT_LIMIT: f64 = 18_446_744_073_709_551_616.0;

/// A character within one call. The host assigns the ordinal and keeps the
/// identity behind it, lending the same one in both lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExperienceRecipient(pub NonZeroU16);

/// A character the rule can see.
#[derive(Clone, Copy, Debug)]
pub struct ExperienceMember<'data> {
    pub recipient: ExperienceRecipient,
    pub level: NonZeroU16,
    pub class_key: &'data str,
}

/// A character who damaged the monster.
#[derive(Clone, Copy, Debug)]
pub struct ExperienceContributor<'data> {
    pub member: ExperienceMember<'data>,
    pub damage: NonZeroU32,
}

/// How the host splits the kill. It decides who receives a share.
#[derive(Clone, Copy, Debug)]
pub enum ExperienceDivision<'data> {
    /// One share for each contributor.
    Individual,
    /// One share for each of these eligible members, plus a common total.
    Party(&'data [ExperienceMember<'data>]),
}

/// Read-only facts of one monster kill, fixed by the host when it confirms it.
#[derive(Clone, Copy, Debug)]
pub struct MonsterExperience<'data> {
    pub monster_level: u16,
    pub monster_max_life: NonZeroU32,
    /// Level of the effective finisher, who may be in neither list.
    pub finisher_level: NonZeroU16,
    pub contributions: &'data [ExperienceContributor<'data>],
    pub division: ExperienceDivision<'data>,
}

/// A raw draw from 0 to 32,767 that a rule asks the host for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExperienceRoll {
    Contributor(ExperienceRecipient),
    Party,
}

/// Base experience of one recipient, before the host's caps and bonuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExperienceShare {
    pub recipient: ExperienceRecipient,
    pub base_experience: u64,
}

/// A validated proposal with exactly one share per recipient, in the order the
/// rule listed them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonsterExperienceProposal {
    pub shares: Vec<ExperienceShare>,
    /// Present only for a party kill. The host never rebuilds it from the shares.
    pub party_total: Option<u64>,
}

/// Editor declarations for a monster experience module.
pub fn monster_experience_declarations() -> &'static str {
    include_str!("monster_experience.d.luau")
}

impl Module {
    /// Validate the listener registration before the host publishes the module.
    pub fn validate_monster_experience(
        &self,
        limits: Limits,
    ) -> std::result::Result<(), ListenerError> {
        self.evaluate_profile(EVENT, limits, |lua| {
            self.load_monster_experience(lua).map(drop)
        })
    }

    /// Propose the base experience of one kill in a fresh VM.
    ///
    /// `roll` is called only when the rule asks, at most once per contributor or
    /// once for the party, and must return a value from 0 to 32,767. A failed
    /// evaluation supplies no share.
    pub fn monster_experience(
        &self,
        kill: &MonsterExperience<'_>,
        roll: impl FnMut(ExperienceRoll) -> u16,
        limits: Limits,
    ) -> std::result::Result<MonsterExperienceProposal, ListenerError> {
        self.evaluate_profile(EVENT, limits, |lua| {
            let lent = Lent::check(kill, limits)?;
            let listener = self.load_monster_experience(lua)?;
            let rolls = RefCell::new(Rolls {
                draw: roll,
                asked: BTreeSet::new(),
                limits,
            });
            lua.scope(|scope| {
                let view = kill_view(lua, kill, limits)?;
                method(scope, &view, "roll_for", |args| {
                    let recipient = lent.requested_contributor(args)?;
                    borrow(&rolls)?.lend(ExperienceRoll::Contributor(recipient))
                })?;
                method(scope, &view, "party_roll", |args| {
                    lent.check_party_roll(args)?;
                    borrow(&rolls)?.lend(ExperienceRoll::Party)
                })?;
                seal(lua, &view, "kill")?;
                limits.check()?;
                let returned = listener.call(view)?;
                lent.proposal(lua, returned, limits).map_err(|error| {
                    if let Some(line) = listener.info().line_defined {
                        Error::runtime(format!("{}:{line}: {error}", self.name))
                    } else {
                        error
                    }
                })
            })
        })
    }

    fn load_monster_experience(&self, lua: &Lua) -> Result<Function> {
        let mut listener = None;
        self.load_profile(lua, EVENT, None, |mut args| {
            let [Value::Function(function)] = args.make_contiguous() else {
                return Err(Error::runtime("on_monster_experience expects one function"));
            };
            if listener.is_some() {
                return Err(Error::runtime("duplicate on_monster_experience"));
            }
            listener = Some(function.clone());
            Ok(())
        })?;
        listener.ok_or_else(|| Error::runtime("missing on_monster_experience"))
    }
}

/// The ordinals of one call, against which requests and results are checked.
struct Lent {
    contributors: BTreeSet<ExperienceRecipient>,
    /// Eligible members of a party kill, or `None` for an individual one.
    party: Option<BTreeSet<ExperienceRecipient>>,
}

impl Lent {
    fn check(kill: &MonsterExperience<'_>, limits: Limits) -> Result<Self> {
        let contributors = unique(
            kill.contributions.iter().map(|c| c.member.recipient),
            "contributor",
            limits,
        )?;
        let party = match kill.division {
            ExperienceDivision::Individual => None,
            ExperienceDivision::Party(members) => Some(unique(
                members.iter().map(|m| m.recipient),
                "party member",
                limits,
            )?),
        };
        Ok(Self {
            contributors,
            party,
        })
    }

    fn requested_contributor(&self, args: &[Value]) -> Result<ExperienceRecipient> {
        let [value] = args else {
            return Err(Error::runtime("roll_for expects one recipient"));
        };
        if self.party.is_some() {
            return Err(Error::runtime("roll_for works only in individual mode"));
        }
        let recipient = ordinal(value)?;
        if !self.contributors.contains(&recipient) {
            return Err(Error::runtime(format!(
                "recipient {} is not a contributor",
                recipient.0
            )));
        }
        Ok(recipient)
    }

    fn check_party_roll(&self, args: &[Value]) -> Result<()> {
        if !args.is_empty() {
            return Err(Error::runtime("party_roll expects no arguments"));
        }
        match &self.party {
            None => Err(Error::runtime("party_roll works only in party mode")),
            Some(members) if members.is_empty() => {
                Err(Error::runtime("party_roll has no eligible party members"))
            }
            Some(_) => Ok(()),
        }
    }

    fn proposal(
        &self,
        lua: &Lua,
        mut returned: MultiValue,
        limits: Limits,
    ) -> Result<MonsterExperienceProposal> {
        let [value] = returned.make_contiguous() else {
            return Err(Error::runtime(
                "on_monster_experience must return one proposal",
            ));
        };
        let proposal = plain(value, "proposal")?;
        only_members(proposal, "proposal", ["shares", "party_total"], limits)?;
        let shares = self.shares(lua, &proposal.raw_get("shares")?, limits)?;
        let total: Value = proposal.raw_get("party_total")?;
        let party_total = match (&self.party, total) {
            (Some(_), total) => Some(amount(lua, &total, "party_total")?),
            (None, Value::Nil) => None,
            (None, _) => return Err(Error::runtime("party_total only in party mode")),
        };
        Ok(MonsterExperienceProposal {
            shares,
            party_total,
        })
    }

    /// Require exactly one record for each recipient. The first key past their
    /// number stops the walk, so host work stays bounded by what was lent.
    fn shares(&self, lua: &Lua, value: &Value, limits: Limits) -> Result<Vec<ExperienceShare>> {
        let recipients = self.party.as_ref().unwrap_or(&self.contributors);
        let not_dense = || {
            Error::runtime(format!(
                "shares must be a dense list of at most {} records",
                recipients.len()
            ))
        };
        let mut records = BTreeMap::new();
        plain(value, "shares")?.for_each::<Value, Value>(|key, record| {
            limits.check()?;
            let index: usize = number(&key, "share index").map_err(|_| not_dense())?;
            if !(1..=recipients.len()).contains(&index) {
                return Err(not_dense());
            }
            records.insert(index, record);
            Ok(())
        })?;
        if records.keys().copied().ne(1..=records.len()) {
            return Err(not_dense());
        }

        let mut pending = recipients.clone();
        let mut shares = Vec::with_capacity(records.len());
        for record in records.values() {
            limits.check()?;
            let record = plain(record, "share")?;
            only_members(record, "share", ["recipient", "base_experience"], limits)?;
            let recipient = ordinal(&record.raw_get("recipient")?)?;
            let id = recipient.0;
            if !recipients.contains(&recipient) {
                return Err(Error::runtime(format!("unknown recipient {id}")));
            }
            if !pending.remove(&recipient) {
                return Err(Error::runtime(format!(
                    "duplicate share for recipient {id}"
                )));
            }
            let base_experience = amount(
                lua,
                &record.raw_get("base_experience")?,
                &format!("base_experience for recipient {id}"),
            )?;
            shares.push(ExperienceShare {
                recipient,
                base_experience,
            });
        }
        if let Some(missing) = pending.first() {
            return Err(Error::runtime(format!(
                "missing share for recipient {}",
                missing.0
            )));
        }
        Ok(shares)
    }
}

struct Rolls<F> {
    draw: F,
    asked: BTreeSet<ExperienceRoll>,
    limits: Limits,
}

impl<F: FnMut(ExperienceRoll) -> u16> Rolls<F> {
    fn lend(&mut self, request: ExperienceRoll) -> Result<u16> {
        if !self.asked.insert(request) {
            return Err(Error::runtime("this roll was already requested"));
        }
        let value = (self.draw)(request);
        self.limits.check()?;
        if value > MAX_ROLL {
            return Err(Error::runtime(format!(
                "host roll must be between 0 and {MAX_ROLL}"
            )));
        }
        Ok(value)
    }
}

fn borrow<T>(cell: &RefCell<T>) -> Result<std::cell::RefMut<'_, T>> {
    cell.try_borrow_mut()
        .map_err(|_| Error::RecursiveMutCallback)
}

fn unique(
    lent: impl Iterator<Item = ExperienceRecipient>,
    kind: &str,
    limits: Limits,
) -> Result<BTreeSet<ExperienceRecipient>> {
    let mut seen = BTreeSet::new();
    for recipient in lent {
        limits.check()?;
        if !seen.insert(recipient) {
            return Err(Error::runtime(format!("duplicate {kind} {}", recipient.0)));
        }
    }
    Ok(seen)
}

fn kill_view(lua: &Lua, kill: &MonsterExperience<'_>, limits: Limits) -> Result<Table> {
    let contributions = lua.create_table()?;
    for contribution in kill.contributions {
        limits.check()?;
        let view = member_view(lua, contribution.member)?;
        view.set("damage", contribution.damage.get())?;
        seal(lua, &view, "contribution")?;
        contributions.push(view)?;
    }
    seal_list(lua, &contributions, "kill.contributions")?;

    let (mode, members) = match kill.division {
        ExperienceDivision::Individual => ("individual", &[][..]),
        ExperienceDivision::Party(members) => ("party", members),
    };
    let party = lua.create_table()?;
    for &member in members {
        limits.check()?;
        let view = member_view(lua, member)?;
        seal(lua, &view, "member")?;
        party.push(view)?;
    }
    seal_list(lua, &party, "kill.party_members")?;

    let view = lua.create_table()?;
    view.set("mode", mode)?;
    view.set("monster_level", kill.monster_level)?;
    view.set("monster_max_life", kill.monster_max_life.get())?;
    view.set("finisher_level", kill.finisher_level.get())?;
    view.set("contributions", contributions)?;
    view.set("party_members", party)?;
    Ok(view)
}

/// Left unsealed so a contribution can add its damage.
fn member_view(lua: &Lua, member: ExperienceMember<'_>) -> Result<Table> {
    let view = lua.create_table()?;
    view.set("recipient", member.recipient.0.get())?;
    view.set("level", member.level.get())?;
    view.set("class_key", member.class_key)?;
    Ok(view)
}

fn only_members(table: &Table, name: &str, known: [&str; 2], limits: Limits) -> Result<()> {
    table.for_each::<Value, Value>(|key, _| {
        limits.check()?;
        if let Value::String(key) = &key
            && known.iter().any(|member| key == member)
        {
            return Ok(());
        }
        Err(Error::runtime(format!("unknown {name} member")))
    })
}

fn ordinal(value: &Value) -> Result<ExperienceRecipient> {
    NonZeroU16::new(number(value, "recipient")?)
        .map(ExperienceRecipient)
        .ok_or_else(|| Error::runtime("recipient must be between 1 and 65535"))
}

/// A whole number from 0 up to, but excluding, `2^64`. Every such `f64` has an
/// exact `u64`, so nothing is truncated or saturated.
fn amount(lua: &Lua, value: &Value, name: &str) -> Result<u64> {
    let exact = match *value {
        Value::Integer(n) => u64::try_from(n).ok(),
        Value::Number(n) if (0.0..AMOUNT_LIMIT).contains(&n) && n.fract() == 0.0 => {
            u64::from_lua(Value::Number(n), lua).ok()
        }
        _ => None,
    };
    exact.ok_or_else(|| Error::runtime(format!("{name} must be a whole number from 0 below 2^64")))
}
