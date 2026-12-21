use mlua::{Error, Function, Lua, MultiValue, Result, Value};

use crate::{
    Limits, ListenerError, Module,
    values::{number, seal},
};

const EVENT: &str = "on_vault_withdrawal_fee";

/// The operation for which the host requests a quotation.
#[derive(Clone, Copy, Debug)]
pub enum VaultWithdrawalKind {
    Item,
    Zen,
}

impl VaultWithdrawalKind {
    fn name(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Zen => "zen",
        }
    }
}

/// Read-only input for one quotation. The host owns authorization and charging.
#[derive(Clone, Copy, Debug)]
pub struct VaultWithdrawalFee {
    pub level: u16,
    pub has_pin: bool,
    pub kind: VaultWithdrawalKind,
    pub default_fee_zen: u32,
    pub max_zen: u32,
}

/// Editor declarations for a vault fee module.
pub fn vault_fee_declarations() -> &'static str {
    include_str!("vault_fee.d.luau")
}

impl Module {
    /// Validate the listener registration before the host starts serving requests.
    pub fn validate_vault_withdrawal_fee(
        &self,
        limits: Limits,
    ) -> std::result::Result<(), ListenerError> {
        self.evaluate_profile(EVENT, limits, |lua| self.load_vault_fee(lua).map(drop))
    }

    /// Quote a fee, including an explicit zero, in a fresh VM.
    pub fn vault_withdrawal_fee(
        &self,
        input: VaultWithdrawalFee,
        limits: Limits,
    ) -> std::result::Result<u32, ListenerError> {
        self.evaluate_profile(EVENT, limits, |lua| {
            let listener = self.load_vault_fee(lua)?;
            let view = lua.create_table()?;
            view.set("level", input.level)?;
            view.set("has_pin", input.has_pin)?;
            view.set("kind", input.kind.name())?;
            view.set("default_fee_zen", input.default_fee_zen)?;
            view.set("max_zen", input.max_zen)?;
            seal(lua, &view, "withdrawal")?;
            limits.check()?;
            let returned = listener.call(view)?;
            fee_in_zen(returned, input.max_zen).map_err(|error| {
                if let Some(line) = listener.info().line_defined {
                    Error::runtime(format!("{}:{line}: {error}", self.name))
                } else {
                    error
                }
            })
        })
    }

    fn load_vault_fee(&self, lua: &Lua) -> Result<Function> {
        let mut listener = None;
        self.load_profile(lua, EVENT, None, |mut args| {
            let [Value::Function(function)] = args.make_contiguous() else {
                return Err(Error::runtime(
                    "on_vault_withdrawal_fee expects one function",
                ));
            };
            if listener.is_some() {
                return Err(Error::runtime("duplicate on_vault_withdrawal_fee"));
            }
            listener = Some(function.clone());
            Ok(())
        })?;
        listener.ok_or_else(|| Error::runtime("missing on_vault_withdrawal_fee"))
    }
}

fn fee_in_zen(mut values: MultiValue, max_zen: u32) -> Result<u32> {
    let [value] = values.make_contiguous() else {
        return Err(Error::runtime(
            "on_vault_withdrawal_fee must return one fee in Zen",
        ));
    };
    let fee = number(value, "vault withdrawal fee in Zen")?;
    if fee > max_zen {
        return Err(Error::runtime(format!(
            "vault withdrawal fee exceeds max_zen ({max_zen})"
        )));
    }
    Ok(fee)
}
