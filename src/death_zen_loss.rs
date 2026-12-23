use mlua::{Error, Function, Lua, MultiValue, Result, Table, Value};

use crate::{
    Limits, ListenerError, Module,
    values::{number, seal},
};

pub(crate) const EVENT: &str = "on_death_zen_loss";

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
            let view = death_view(lua, input)?;
            seal(lua, &view, "death")?;
            limits.check()?;
            self.call_death_listener(&listener, view, |returned| {
                loss_in_zen(returned, input.carried_zen)
            })
        })
    }

    /// Call the listener and point a rejected result at its source line.
    pub(crate) fn call_death_listener<T>(
        &self,
        listener: &Function,
        view: Table,
        decode: impl FnOnce(MultiValue) -> Result<T>,
    ) -> Result<T> {
        let returned = listener.call(view)?;
        decode(returned).map_err(|error| {
            if let Some(line) = listener.info().line_defined {
                Error::runtime(format!("{}:{line}: {error}", self.name))
            } else {
                error
            }
        })
    }

    pub(crate) fn load_death_zen_loss(&self, lua: &Lua) -> Result<Function> {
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

/// The scalar facts, left unsealed so a profile can add its own members.
pub(crate) fn death_view(lua: &Lua, input: DeathZenLoss) -> Result<Table> {
    if input.default_loss_zen > input.carried_zen {
        return Err(Error::runtime("default_loss_zen exceeds carried_zen"));
    }
    let view = lua.create_table()?;
    view.set("level", input.level)?;
    view.set("reputation", input.reputation)?;
    view.set("map_number", input.map_number)?;
    view.set("carried_zen", input.carried_zen)?;
    view.set("default_loss_zen", input.default_loss_zen)?;
    Ok(view)
}

pub(crate) fn amount_within(
    value: &Value,
    name: &str,
    balance_name: &str,
    balance: u32,
) -> Result<u32> {
    let loss = number(value, name)?;
    if loss > balance {
        return Err(Error::runtime(format!("{name} exceeds {balance_name}")));
    }
    Ok(loss)
}

fn loss_in_zen(mut values: MultiValue, carried_zen: u32) -> Result<u32> {
    let [value] = values.make_contiguous() else {
        return Err(Error::runtime(
            "on_death_zen_loss must return one loss in Zen",
        ));
    };
    amount_within(value, "death loss in Zen", "carried_zen", carried_zen)
}
