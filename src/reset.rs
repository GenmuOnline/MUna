//! An imperative listener builds a private plan, never a live mutation.
use crate::{
    Limits, ListenerError, Module, Player, player,
    values::{method, number, seal, text},
};
use mlua::{Error, MultiValue, Result, Value};
use std::{cell::RefCell, num::NonZeroU16};

const EVENT: &str = "on_reset";
const METHODS: [&str; 7] = [
    "set_level",
    "restore_base_stats",
    "add_points",
    "set_points",
    "set_cost",
    "move_to_town",
    "deny",
];

pub fn reset_declarations(classes: &[&str]) -> String {
    player::declarations(classes, include_str!("reset.d.luau"))
}

/// Unspent points after the reset. Addition is checked against the current
/// balance and the active profile by the host before committing.
#[derive(Debug, PartialEq, Eq)]
pub enum Points {
    Keep,
    Add(u32),
    Replace(u32),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResetChanges {
    pub level: NonZeroU16,
    pub points: Points,
    pub cost: u32,
    pub restore_base_stats: bool,
    pub move_to_town: bool,
}

/// The server revalidates this result against the current session and version.
#[derive(Debug, PartialEq, Eq)]
pub enum ResetDecision {
    Deny(String),
    Propose(ResetChanges),
}

#[derive(Default)]
struct Draft {
    level: Option<NonZeroU16>,
    points: Option<Points>,
    cost: Option<u32>,
    restore: bool,
    town: bool,
    denial: Option<String>,
}

impl Draft {
    fn apply(&mut self, action: &str, args: &[Value]) -> Result<()> {
        if self.denial.is_some() {
            return Err(Error::runtime("reset already denied"));
        }
        match (action, args) {
            ("set_level", [v]) if self.level.is_none() => {
                self.level = Some(
                    NonZeroU16::new(number(v, action)?)
                        .ok_or_else(|| Error::runtime("level must be positive"))?,
                );
            }
            ("restore_base_stats", []) if !self.restore => self.restore = true,
            ("move_to_town", []) if !self.town => self.town = true,
            ("set_cost", [v]) if self.cost.is_none() => self.cost = Some(number(v, action)?),
            ("add_points", [v]) if self.points.is_none() => {
                self.points = Some(Points::Add(number(v, action)?))
            }
            ("set_points", [v]) if self.points.is_none() => {
                self.points = Some(Points::Replace(number(v, action)?))
            }
            ("deny", [v]) => self.denial = Some(text(v, "reason")?),
            _ => {
                return Err(Error::runtime(format!(
                    "invalid or repeated reset:{action}"
                )));
            }
        }
        Ok(())
    }

    fn finish(self) -> Result<ResetDecision> {
        if let Some(reason) = self.denial {
            return Ok(ResetDecision::Deny(reason));
        }
        Ok(ResetDecision::Propose(ResetChanges {
            level: self
                .level
                .ok_or_else(|| Error::runtime("expected reset:set_level or reset:deny"))?,
            points: self.points.unwrap_or(Points::Keep),
            cost: self.cost.unwrap_or(0),
            restore_base_stats: self.restore,
            move_to_town: self.town,
        }))
    }
}

impl Module {
    /// Run the same policy for a command or an NPC. The supplied player is
    /// immutable. The caller owns validation, charging and persistence.
    pub fn reset(
        &self,
        player: Player<'_>,
        classes: &[&str],
        limits: Limits,
    ) -> std::result::Result<ResetDecision, ListenerError> {
        self.evaluate(EVENT, classes, limits, |lua, scope, classes| {
            let mut listener = None;
            self.load_listeners(lua, EVENT, &classes, |mut args| {
                let [Value::Function(f)] = args.make_contiguous() else {
                    return Err(Error::runtime("on_reset expects exactly one function"));
                };
                if listener.replace(f.clone()).is_some() {
                    return Err(Error::runtime("duplicate on_reset"));
                }
                Ok(())
            })?;
            let listener = listener.ok_or_else(|| Error::runtime("missing on_reset"))?;
            let player = player.lend(scope, &classes)?;
            let draft = RefCell::new(Draft::default());
            lua.scope(|call| {
                let reset = lua.create_table()?;
                for action in METHODS {
                    let draft = &draft;
                    method(call, &reset, action, move |args| {
                        draft.borrow_mut().apply(action, args)
                    })?;
                }
                seal(lua, &reset, "reset")?;
                let result: MultiValue = listener.call((player, reset))?;
                if !result.is_empty() {
                    return Err(Error::runtime("reset listener must not return values"));
                }
                Ok(())
            })?;
            draft.into_inner().finish()
        })
    }
}
