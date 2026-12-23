use mlua::{Error, Function, Lua, MultiValue, Result, Value};

use crate::{
    Limits, ListenerError, Module,
    values::{number, seal},
};

const EVENT: &str = "on_death_zen_loss";

/// Read-only facts of one death by a monster. The host decides when it applies
/// and charges the result to the Zen the character carries.
#[derive(Clone, Copy, Debug)]
pub struct DeathZenLoss {
    pub level: u16,
    pub reputation: u8,
    pub map_number: u16,
    pub carried_zen: u32,
    pub default_loss_zen: u32,
}

/// Editor declarations for a death Zen loss module.
pub fn death_zen_loss_declarations() -> &'static str {
    include_str!("death_zen_loss.d.luau")
}

impl Module {
    /// Validate the listener registration before the host publishes the module.
    pub fn validate_death_zen_loss(
        &self,
        limits: Limits,
    ) -> std::result::Result<(), ListenerError> {
        self.evaluate_profile(EVENT, limits, |lua| self.load_death_zen_loss(lua).map(drop))
    }

    /// Compute the Zen lost, from zero to `carried_zen`, in a fresh VM.
    pub fn death_zen_loss(
        &self,
        input: DeathZenLoss,
        limits: Limits,
    ) -> std::result::Result<u32, ListenerError> {
        self.evaluate_profile(EVENT, limits, |lua| {
            let listener = self.load_death_zen_loss(lua)?;
            let view = lua.create_table()?;
            view.set("level", input.level)?;
            view.set("reputation", input.reputation)?;
            view.set("map_number", input.map_number)?;
            view.set("carried_zen", input.carried_zen)?;
            view.set("default_loss_zen", input.default_loss_zen)?;
            seal(lua, &view, "death")?;
            limits.check()?;
            let returned = listener.call(view)?;
            loss_in_zen(returned, input.carried_zen).map_err(|error| {
                if let Some(line) = listener.info().line_defined {
                    Error::runtime(format!("{}:{line}: {error}", self.name))
                } else {
                    error
                }
            })
        })
    }

    fn load_death_zen_loss(&self, lua: &Lua) -> Result<Function> {
        let mut listener = None;
        self.load_profile(lua, EVENT, None, |mut args| {
            let [Value::Function(function)] = args.make_contiguous() else {
                return Err(Error::runtime("on_death_zen_loss expects one function"));
            };
            if listener.is_some() {
                return Err(Error::runtime("duplicate on_death_zen_loss"));
            }
            listener = Some(function.clone());
            Ok(())
        })?;
        listener.ok_or_else(|| Error::runtime("missing on_death_zen_loss"))
    }
}

fn loss_in_zen(mut values: MultiValue, carried_zen: u32) -> Result<u32> {
    let [value] = values.make_contiguous() else {
        return Err(Error::runtime(
            "on_death_zen_loss must return one loss in Zen",
        ));
    };
    let loss = number(value, "death loss in Zen")?;
    if loss > carried_zen {
        return Err(Error::runtime(format!(
            "death loss exceeds carried_zen ({carried_zen})"
        )));
    }
    Ok(loss)
}
