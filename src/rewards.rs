//! An award request is bound to the host's confirmed winner by its invocation.
use crate::{
    Limits, ListenerError, Module,
    proposals::{item_declarations, item_references, reference_key, references, reject_values},
    values::{method, number, plain, seal, text},
};
use mlua::{Error, Result, Value};
use std::cell::RefCell;

const EVENT: &str = "on_win";

/// An item definition or a named, validated reward group.
#[derive(Debug, PartialEq, Eq)]
pub enum RewardSource {
    Item(String),
    Group(String),
}

/// Optional overrides. The host checks the effective values for each eligible item.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RewardSettings {
    pub level: Option<u8>,
    pub excellent_count: Option<u8>,
}

/// A single piece proposed for the winner associated with the host call.
#[derive(Debug, PartialEq, Eq)]
pub struct RewardProposal {
    /// One-based call site within the module.
    pub line: usize,
    pub source: RewardSource,
    pub settings: RewardSettings,
}

impl RewardSettings {
    fn parse(value: Option<&Value>) -> Result<Self> {
        let mut settings = Self::default();
        if let Some(value) = value
            && !matches!(value, Value::Nil)
        {
            plain(value, "reward settings")?.for_each::<Value, Value>(|key, value| {
                let key = text(&key, "reward setting")?;
                match key.as_str() {
                    "level" => settings.level = Some(number(&value, &key)?),
                    "excellent_count" => settings.excellent_count = Some(number(&value, &key)?),
                    _ => return Err(Error::runtime(format!("unknown reward setting {key}"))),
                }
                Ok(())
            })?;
        }
        Ok(settings)
    }
}

impl Module {
    /// Evaluate a policy for the confirmed winner. Supply this generation's
    /// item keys and the already validated group names for this event.
    /// The caller owns recipient identity, validation, selection and delivery.
    ///
    /// Before publishing a candidate, evaluate it with the candidate's actual
    /// item and group keys. Validate and discard the dry-run proposal without
    /// selecting or delivering a prize. Keep the active revision if any check fails.
    pub fn on_win(
        &self,
        item_keys: &[&str],
        groups: &[&str],
        limits: Limits,
    ) -> std::result::Result<Option<RewardProposal>, ListenerError> {
        self.evaluate_proposal(EVENT, limits, |lua, scope, listener| {
            let (items, item_keys) = item_references(lua, scope, item_keys, limits)?;
            let (rewards, group_keys) =
                references(lua, scope, "rewards", groups.iter().copied(), limits)?;
            let result = RefCell::new(None);
            lua.scope(|call| {
                let winner = lua.create_table()?;
                let result = &result;
                for (verb, keys, expected, source) in [
                    (
                        "give",
                        item_keys,
                        "an item definition",
                        RewardSource::Item as fn(_) -> _,
                    ),
                    (
                        "give_random",
                        group_keys,
                        "a reward group",
                        RewardSource::Group,
                    ),
                ] {
                    method(call, &winner, verb, move |args| {
                        let [reference, settings @ ..] = args else {
                            return Err(Error::runtime(format!("winner:{verb} requires a target")));
                        };
                        if settings.len() > 1 {
                            return Err(Error::runtime(format!(
                                "too many arguments to winner:{verb}"
                            )));
                        }
                        if result.borrow().is_some() {
                            return Err(Error::runtime("winner already has a reward proposal"));
                        }
                        let source = source(reference_key(&keys, reference, expected)?);
                        let settings = RewardSettings::parse(settings.first())?;
                        let line = lua
                            .inspect_stack(1, |frame| frame.current_line())
                            .flatten()
                            .ok_or_else(|| {
                                Error::runtime(format!("missing winner:{verb} call site"))
                            })?;
                        result.replace(Some(RewardProposal {
                            line,
                            source,
                            settings,
                        }));
                        Ok(())
                    })?;
                }
                seal(lua, &winner, "winner")?;
                limits.check()?;
                reject_values(listener.call((winner, rewards, items))?, EVENT)
            })?;
            Ok(result.into_inner())
        })
    }
}

/// Generate the dedicated winner profile using the host's item and group keys.
pub fn reward_declarations(items: &[&str], groups: &[&str]) -> String {
    let mut out = item_declarations(items);
    out.push('\n');
    out.push_str(include_str!("rewards.d.luau"));
    crate::starter::catalog(&mut out, "Rewards", groups, "RewardGroup");
    out.push_str("\ndeclare MUna: {\n    read on_win: (callback: (winner: Winner, rewards: Rewards, items: Items) -> ()) -> (),\n}\n");
    out
}
