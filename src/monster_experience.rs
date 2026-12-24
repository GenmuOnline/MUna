//! The base experience one monster kill proposes to its recipients.

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    num::{NonZeroU16, NonZeroU32},
};

use mlua::{AnyUserData, Error, FromLua, Function, Lua, MultiValue, Result, Table, Value};

use crate::{
    Limits, ListenerError, Module,
    values::{close, method, number, plain, seal, seal_list},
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
    /// Key of the character's class in the generation's catalog.
    pub class: &'data str,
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
/// host lent them, whatever order the rule listed them in: `contributions` for
/// an individual kill, the party members otherwise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonsterExperienceProposal {
    pub shares: Vec<ExperienceShare>,
    /// Present only for a party kill, and zero without eligible members. The
    /// host never rebuilds it from the shares.
    pub party_total: Option<u64>,
}

/// Editor declarations for a monster experience module of a generation with
/// these class keys.
pub fn monster_experience_declarations(classes: &[&str]) -> String {
    let mut profile = include_str!("monster_experience.d.luau").to_owned();
    crate::starter::catalog(&mut profile, "Classes", classes, "CharacterClass");
    profile.push_str(
        "\ndeclare MUna: {\n    read on_monster_experience: (callback: (kill: MonsterExperience, classes: Classes) -> MonsterExperienceProposal) -> (),\n}\n",
    );
    profile
}

impl Module {
    /// Validate the listener registration before the host publishes the module.
    pub fn validate_monster_experience(
        &self,
        limits: Limits,
    ) -> std::result::Result<(), ListenerError> {
        let phase = Cell::new("load");
        self.evaluate_profile(EVENT, limits, |lua| {
            self.load_monster_experience(lua).map(drop)
        })
        .map_err(|error| in_phase(&phase, error))
    }

    /// Propose the base experience of one kill in a fresh VM.
    ///
    /// `classes` are the class keys of the generation. The rule receives them as
    /// its second argument, and every lent class must be one of them.
    ///
    /// `roll` is called only when the rule asks, at most once per contributor or
    /// once for the party, and must return a value from 0 to 32,767. A failed
    /// evaluation supplies no share. Its message starts with the phase which
    /// failed: `validation` of the host's class keys, ordinals and classes,
    /// `load` of the module, `lend` of the views, `call` of the rule or `decode`
    /// of its proposal.
    pub fn monster_experience(
        &self,
        kill: &MonsterExperience<'_>,
        classes: &[&str],
        roll: impl FnMut(ExperienceRoll) -> u16,
        limits: Limits,
    ) -> std::result::Result<MonsterExperienceProposal, ListenerError> {
        let phase = Cell::new("load");
        self.evaluate_profile(EVENT, limits, |lua| {
            phase.set("validation");
            let lent = Lent::check(kill, classes, limits)?;
            phase.set("load");
            let listener = self.load_monster_experience(lua)?;
            phase.set("lend");
            let rolls = RefCell::new(Rolls {
                draw: roll,
                asked: BTreeSet::new(),
                limits,
            });
            lua.scope(|scope| {
                let classes = crate::catalog::classes(lua, scope, classes)?;
                let view = kill_view(lua, kill, &classes, limits)?;
                let returned = call_listener(lua, &listener, view, classes, &lent, &rolls, &phase)?;
                phase.set("decode");
                lent.proposal(lua, returned, limits).map_err(|error| {
                    if let Some(line) = listener.info().line_defined {
                        Error::runtime(format!("{}:{line}: {error}", self.name))
                    } else {
                        error
                    }
                })
            })
        })
        .map_err(|error| in_phase(&phase, error))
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
        let listener = listener.ok_or_else(|| Error::runtime("missing on_monster_experience"))?;
        check_arity(&listener)?;
        Ok(listener)
    }
}

/// A rule receives `kill` and `classes`. Luau would fill any further parameter
/// with `nil`, so a rule expecting more would propose from the wrong facts.
fn check_arity(listener: &Function) -> Result<()> {
    let info = listener.info();
    if info.num_params <= 2 && !info.is_vararg {
        return Ok(());
    }
    let variadic = if info.is_vararg { " and `...`" } else { "" };
    Err(Error::runtime(format!(
        "on_monster_experience expects at most 2 parameters (kill, classes) without `...`, \
         but the rule declares {}{variadic}",
        info.num_params
    )))
}

fn in_phase(phase: &Cell<&str>, mut error: ListenerError) -> ListenerError {
    error.message = format!("{}: {}", phase.get(), error.message);
    error
}

/// Invoke the rule with the roll methods, which expire when this returns.
fn call_listener<F: FnMut(ExperienceRoll) -> u16>(
    lua: &Lua,
    listener: &Function,
    view: Table,
    classes: Table,
    lent: &Lent,
    rolls: &RefCell<Rolls<F>>,
    phase: &Cell<&str>,
) -> Result<MultiValue> {
    lua.scope(|scope| {
        method(scope, &view, "roll_for", |args| {
            let recipient = lent.requested_contributor(args)?;
            borrow(rolls)?.lend(ExperienceRoll::Contributor(recipient))
        })?;
        method(scope, &view, "party_roll", |args| {
            lent.check_party_roll(args)?;
            borrow(rolls)?.lend(ExperienceRoll::Party)
        })?;
        seal(lua, &view, "kill")?;
        borrow(rolls)?.limits.check()?;
        phase.set("call");
        listener.call((view, classes))
    })
}

/// The ordinals of one list, in the order the host lent them.
struct Recipients {
    order: Vec<ExperienceRecipient>,
    set: BTreeSet<ExperienceRecipient>,
}

impl Recipients {
    fn unique(
        lent: impl Iterator<Item = ExperienceRecipient>,
        kind: &str,
        limits: Limits,
    ) -> Result<Self> {
        let mut recipients = Self {
            order: Vec::new(),
            set: BTreeSet::new(),
        };
        for recipient in lent {
            limits.check()?;
            if !recipients.set.insert(recipient) {
                return Err(Error::runtime(format!("duplicate {kind} {}", recipient.0)));
            }
            recipients.order.push(recipient);
        }
        Ok(recipients)
    }
}

fn check_class(member: &ExperienceMember<'_>, keys: &BTreeSet<&str>) -> Result<()> {
    let class = member.class;
    if keys.contains(class) {
        return Ok(());
    }
    let hint = keys
        .iter()
        .find(|key| close(class, key))
        .map(|key| format!("; did you mean classes.{key}?"))
        .unwrap_or_default();
    Err(Error::runtime(format!(
        "recipient {} has class {class:?}, which is not in the generation's classes{hint}",
        member.recipient.0
    )))
}

/// The ordinals of one call, against which requests and results are checked.
struct Lent {
    contributors: Recipients,
    /// Eligible members of a party kill, or `None` for an individual one.
    party: Option<Recipients>,
}

impl Lent {
    /// Every fact the host could get wrong, checked before the module runs.
    fn check(kill: &MonsterExperience<'_>, classes: &[&str], limits: Limits) -> Result<Self> {
        let mut keys = BTreeSet::new();
        for &key in classes {
            limits.check()?;
            if key.is_empty() || key.contains('\0') || !keys.insert(key) {
                return Err(Error::runtime(format!(
                    "invalid or duplicate catalog key {key:?}"
                )));
            }
        }

        let contributors = Recipients::unique(
            kill.contributions.iter().map(|c| c.member.recipient),
            "contributor",
            limits,
        )?;
        let party = match kill.division {
            ExperienceDivision::Individual => None,
            ExperienceDivision::Party(members) => Some(Recipients::unique(
                members.iter().map(|m| m.recipient),
                "party member",
                limits,
            )?),
        };
        let members = match kill.division {
            ExperienceDivision::Individual => &[][..],
            ExperienceDivision::Party(members) => members,
        };
        for member in kill.contributions.iter().map(|c| &c.member).chain(members) {
            limits.check()?;
            check_class(member, &keys)?;
        }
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
        if !self.contributors.set.contains(&recipient) {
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
            Some(members) if members.order.is_empty() => {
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
            (Some(members), total) => {
                let total = amount(lua, &total, "party_total")?;
                if members.order.is_empty() && total != 0 {
                    return Err(Error::runtime(
                        "party_total must be zero without eligible party members",
                    ));
                }
                Some(total)
            }
            (None, Value::Nil) => None,
            (None, _) => return Err(Error::runtime("party_total only in party mode")),
        };
        Ok(MonsterExperienceProposal {
            shares,
            party_total,
        })
    }

    /// Require exactly one record for each recipient. The first key past their
    /// number stops the walk, so no more records than that are kept. Luau still
    /// scans the empty slots of the table, which the VM's memory budget bounds.
    fn shares(&self, lua: &Lua, value: &Value, limits: Limits) -> Result<Vec<ExperienceShare>> {
        let recipients = self.party.as_ref().unwrap_or(&self.contributors);
        let count = recipients.order.len();
        let not_dense = || {
            Error::runtime(format!(
                "shares must be a dense list of at most {count} records"
            ))
        };
        let mut records = BTreeMap::new();
        plain(value, "shares")?.for_each::<Value, Value>(|key, record| {
            limits.check()?;
            let index: usize = number(&key, "share index").map_err(|_| not_dense())?;
            if !(1..=count).contains(&index) {
                return Err(not_dense());
            }
            records.insert(index, record);
            Ok(())
        })?;
        limits.check()?;
        if records.keys().copied().ne(1..=records.len()) {
            return Err(not_dense());
        }

        let mut amounts = BTreeMap::new();
        for record in records.values() {
            limits.check()?;
            let record = plain(record, "share")?;
            only_members(record, "share", ["recipient", "base_experience"], limits)?;
            let recipient = ordinal(&record.raw_get("recipient")?)?;
            let id = recipient.0;
            if !recipients.set.contains(&recipient) {
                return Err(Error::runtime(format!("unknown recipient {id}")));
            }
            let base_experience = amount(
                lua,
                &record.raw_get("base_experience")?,
                &format!("base_experience for recipient {id}"),
            )?;
            if amounts.insert(recipient, base_experience).is_some() {
                return Err(Error::runtime(format!(
                    "duplicate share for recipient {id}"
                )));
            }
        }
        recipients
            .order
            .iter()
            .map(|&recipient| {
                limits.check()?;
                let base_experience = *amounts.get(&recipient).ok_or_else(|| {
                    Error::runtime(format!("missing share for recipient {}", recipient.0))
                })?;
                Ok(ExperienceShare {
                    recipient,
                    base_experience,
                })
            })
            .collect()
    }
}

struct Rolls<F> {
    draw: F,
    asked: BTreeSet<ExperienceRoll>,
    limits: Limits,
}

impl<F: FnMut(ExperienceRoll) -> u16> Rolls<F> {
    fn lend(&mut self, request: ExperienceRoll) -> Result<u16> {
        self.limits.check()?;
        if !self.asked.insert(request) {
            return Err(Error::runtime(match request {
                ExperienceRoll::Contributor(recipient) => format!(
                    "the roll for recipient {} was already requested",
                    recipient.0
                ),
                ExperienceRoll::Party => "the party roll was already requested".to_owned(),
            }));
        }
        let value = (self.draw)(request);
        // An invalid draw is named even when it also arrived late.
        if value > MAX_ROLL {
            return Err(Error::runtime(format!(
                "host roll must be between 0 and {MAX_ROLL}"
            )));
        }
        self.limits.check()?;
        Ok(value)
    }
}

fn borrow<T>(cell: &RefCell<T>) -> Result<std::cell::RefMut<'_, T>> {
    cell.try_borrow_mut()
        .map_err(|_| Error::RecursiveMutCallback)
}

fn kill_view(
    lua: &Lua,
    kill: &MonsterExperience<'_>,
    classes: &Table,
    limits: Limits,
) -> Result<Table> {
    let contributions = lua.create_table()?;
    for contribution in kill.contributions {
        limits.check()?;
        let view = member_view(lua, contribution.member, classes)?;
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
        let view = member_view(lua, member, classes)?;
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
fn member_view(lua: &Lua, member: ExperienceMember<'_>, classes: &Table) -> Result<Table> {
    let class: AnyUserData = classes.get(member.class)?;
    let view = lua.create_table()?;
    view.set("recipient", member.recipient.0.get())?;
    view.set("level", member.level.get())?;
    view.set("class", class)?;
    Ok(view)
}

fn only_members(table: &Table, name: &str, known: [&str; 2], limits: Limits) -> Result<()> {
    table.for_each::<Value, Value>(|key, _| {
        limits.check()?;
        let written = match &key {
            Value::String(key) if known.iter().any(|member| key == member) => return Ok(()),
            Value::String(key) => format!(" {}", quoted(&key.as_bytes())),
            _ => String::new(),
        };
        let [first, second] = known;
        Err(Error::runtime(format!(
            "unknown {name} member{written}; expected {first} or {second}"
        )))
    })?;
    limits.check()
}

/// Quote a key the rule wrote, cutting a long one before it is copied and
/// escaped outside the VM's memory budget.
fn quoted(key: &[u8]) -> String {
    const SHOWN: usize = 40;
    match key.get(..SHOWN) {
        Some(start) if key.len() > SHOWN => format!(
            "{:?} (cut from {} bytes)",
            String::from_utf8_lossy(start),
            key.len()
        ),
        _ => format!("{:?}", String::from_utf8_lossy(key)),
    }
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

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn roll_methods_expire_when_the_rule_returns_or_fails() -> Result<()> {
        let lua = Lua::new();
        let limits = Limits {
            memory_bytes: std::num::NonZeroUsize::MAX,
            deadline: Instant::now() + Duration::from_secs(5),
        };
        let one = ExperienceRecipient(NonZeroU16::MIN);
        let member = ExperienceMember {
            recipient: one,
            level: NonZeroU16::MIN,
            class: "dark_knight",
        };
        let contributions = [ExperienceContributor {
            member,
            damage: NonZeroU32::MIN,
        }];
        for (division, method, request) in [
            (ExperienceDivision::Individual, "roll_for", "kill, 1"),
            (
                ExperienceDivision::Party(std::slice::from_ref(&member)),
                "party_roll",
                "kill",
            ),
        ] {
            for (outcome, succeeds) in [("return", true), ("error('failed rule')", false)] {
                let kill = MonsterExperience {
                    monster_level: 1,
                    monster_max_life: NonZeroU32::MIN,
                    finisher_level: NonZeroU16::MIN,
                    contributions: &contributions,
                    division,
                };
                let listener: Function = lua
                    .load(format!(
                        "return function(kill) \
                             saved_kill, saved_method = kill, kill.{method} {outcome} end"
                    ))
                    .eval()?;
                let mut draws = 0;
                let rolls = RefCell::new(Rolls {
                    draw: |_| {
                        draws += 1;
                        0
                    },
                    asked: BTreeSet::new(),
                    limits,
                });
                let lent = Lent::check(&kill, &["dark_knight"], limits)?;
                let phase = Cell::new("lend");
                lua.scope(|scope| {
                    let classes = crate::catalog::classes(&lua, scope, &["dark_knight"])?;
                    let view = kill_view(&lua, &kill, &classes, limits)?;
                    let returned =
                        call_listener(&lua, &listener, view, classes, &lent, &rolls, &phase);
                    assert_eq!(returned.is_ok(), succeeds, "{method}");
                    let request = request.replace("kill", "saved_kill");
                    let error = lua
                        .load(format!("return saved_method({request})"))
                        .eval::<Value>()
                        .unwrap_err()
                        .to_string();
                    assert!(error.contains("destructed"), "{method}: {error}");
                    Ok(())
                })?;
                assert!(rolls.borrow().asked.is_empty(), "{method}");
                drop(rolls);
                assert_eq!(draws, 0, "{method}");
            }
        }
        Ok(())
    }
}
