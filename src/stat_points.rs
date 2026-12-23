//! The attribute points a character gains on reaching a level.

use std::{cell::Cell, num::NonZeroU16};

use mlua::{AnyUserData, Error, Function, Lua, MultiValue, Result, Table, Value};

use crate::{
    Limits, ListenerError, Module,
    catalog::{class_hint, host_keys},
    module::{check_parameters, in_phase},
    values::{number, seal},
};

const EVENT: &str = "on_stat_points";

/// Read-only facts of one level reached. The host decides when it applies the points.
#[derive(Clone, Copy, Debug)]
pub struct StatLevelUp<'data> {
    /// Key of the character's class in the generation's catalog.
    pub class: &'data str,
    /// The level just reached.
    pub level: NonZeroU16,
    /// Points of the host's own table for this class and level, with no
    /// character's bonus.
    pub default_points: u16,
}

/// Editor declarations for a stat points module of a generation with these class keys.
pub fn stat_points_declarations(classes: &[&str]) -> String {
    let mut profile = include_str!("stat_points.d.luau").to_owned();
    crate::starter::catalog(&mut profile, "Classes", classes, "CharacterClass");
    profile.push_str(
        "\ndeclare MUna: {\n    read on_stat_points: (callback: (level_up: StatLevelUp, classes: Classes) -> number) -> (),\n}\n",
    );
    profile
}

impl Module {
    /// Validate the listener registration before the host publishes the module.
    pub fn validate_stat_points(&self, limits: Limits) -> std::result::Result<(), ListenerError> {
        let phase = Cell::new("load");
        self.evaluate_profile(EVENT, limits, |lua| self.load_stat_points(lua).map(drop))
            .map_err(|error| in_phase(&phase, error))
    }

    /// Decide the points of one level reached, from zero to `max_points`, in a fresh VM.
    ///
    /// `classes` are the class keys of the generation. The rule receives them as
    /// its second argument, and the lent class must be one of them.
    ///
    /// `default_points` is not compared with `max_points`: a rule which returns a
    /// table value above the maximum is rejected.
    ///
    /// A failed evaluation supplies no points. Its message starts with the phase
    /// which failed: `validation` of the host's class keys and class, `load` of
    /// the module, `lend` of the views, `call` of the rule or `decode` of its
    /// result.
    pub fn stat_points(
        &self,
        level_up: &StatLevelUp<'_>,
        classes: &[&str],
        max_points: u16,
        limits: Limits,
    ) -> std::result::Result<u16, ListenerError> {
        let phase = Cell::new("load");
        // A deadline check closes each step, so that a late step is the one reported.
        self.evaluate_profile(EVENT, limits, |lua| {
            limits.check()?;
            phase.set("validation");
            check_facts(level_up, classes, limits)?;
            limits.check()?;
            phase.set("load");
            let listener = self.load_stat_points(lua)?;
            limits.check()?;
            phase.set("lend");
            lua.scope(|scope| {
                let classes = crate::catalog::classes(lua, scope, classes)?;
                let view = level_up_view(lua, level_up, classes.get(level_up.class)?)?;
                limits.check()?;
                phase.set("call");
                let returned = listener.call((view, classes))?;
                limits.check()?;
                phase.set("decode");
                points(returned, max_points).map_err(|error| {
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

    fn load_stat_points(&self, lua: &Lua) -> Result<Function> {
        let mut listener = None;
        self.load_profile(lua, EVENT, None, |mut args| {
            let [Value::Function(function)] = args.make_contiguous() else {
                return Err(Error::runtime("on_stat_points expects one function"));
            };
            if listener.is_some() {
                return Err(Error::runtime("duplicate on_stat_points"));
            }
            check_parameters(function, EVENT, ["level_up", "classes"])?;
            listener = Some(function.clone());
            Ok(())
        })?;
        listener.ok_or_else(|| Error::runtime("missing on_stat_points"))
    }
}

/// Every fact the host could get wrong, checked before the module runs.
fn check_facts(level_up: &StatLevelUp<'_>, classes: &[&str], limits: Limits) -> Result<()> {
    let keys = host_keys(classes, limits)?;
    let class = level_up.class;
    if keys.contains(class) {
        return Ok(());
    }
    Err(Error::runtime(format!(
        "class {class:?} of the level up is not in the generation's classes{}",
        class_hint(class, &keys)
    )))
}

fn level_up_view(lua: &Lua, level_up: &StatLevelUp<'_>, class: AnyUserData) -> Result<Table> {
    let view = lua.create_table()?;
    view.set("class", class)?;
    view.set("level", level_up.level.get())?;
    view.set("default_points", level_up.default_points)?;
    seal(lua, &view, "level_up")?;
    Ok(view)
}

fn points(mut returned: MultiValue, max_points: u16) -> Result<u16> {
    let [value] = returned.make_contiguous() else {
        return Err(Error::runtime("on_stat_points must return one number"));
    };
    number(value, "stat points")
        .ok()
        .filter(|&points| points <= max_points)
        .ok_or_else(|| {
            // A number is safe to repeat. Any other value only names its type.
            let returned = match &*value {
                Value::Integer(n) => n.to_string(),
                // `Debug` keeps a tiny or huge number short, as in `1e-300`.
                Value::Number(n) => format!("{n:?}"),
                other => other.type_name().to_owned(),
            };
            Error::runtime(format!(
                "stat points must be a whole number from 0 to {max_points}, not {returned}"
            ))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lent_class_expires_when_the_rule_returns_or_fails() -> Result<()> {
        let lua = Lua::new();
        let level_up = StatLevelUp {
            class: "dark_lord",
            level: NonZeroU16::MIN,
            default_points: 5,
        };
        for (outcome, succeeds) in [("return 1", true), ("error('failed rule')", false)] {
            let listener: Function = lua
                .load(format!(
                    "return function(level_up) saved = level_up.class {outcome} end"
                ))
                .eval()?;
            lua.scope(|scope| {
                let classes = crate::catalog::classes(&lua, scope, &["dark_lord"])?;
                let view = level_up_view(&lua, &level_up, classes.get("dark_lord")?)?;
                let returned = listener.call::<MultiValue>((view, classes));
                assert_eq!(returned.is_ok(), succeeds, "{outcome}");
                assert_eq!(lua.load("return saved.key").eval::<String>()?, "dark_lord");
                Ok(())
            })?;
            let error = lua
                .load("return saved.key")
                .eval::<Value>()
                .unwrap_err()
                .to_string();
            assert!(error.contains("destructed"), "{outcome}: {error}");
        }
        Ok(())
    }
}
