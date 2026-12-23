use std::collections::BTreeMap;

use mlua::{Error, Lua, MultiValue, Result, Table, Value};

use crate::{
    DeathZenLoss, Limits, ListenerError, Module,
    death_zen_loss::{EVENT, amount_within, death_view},
    values::{number, plain, seal},
};

/// One vault of the character's account. Position zero is the main one.
#[derive(Clone, Copy, Debug)]
pub struct DeathVault {
    pub position: u16,
    pub zen: u32,
    pub selected: bool,
    pub default_loss_zen: u32,
}

/// Proposed losses. `vaults` holds `(position, loss)` for every lent vault,
/// zeros included, in ascending position order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeathZenLosses {
    pub carried: u32,
    pub vaults: Vec<(u16, u32)>,
}

/// Editor declarations for a death Zen loss module which also sees vaults.
pub fn death_zen_vault_declarations() -> &'static str {
    include_str!("death_zen_vaults.d.luau")
}

type Vaults = BTreeMap<u16, DeathVault>;

impl Module {
    /// Compute the backpack and vault losses of one death in a fresh VM.
    ///
    /// Lend every vault available to the account, as the host's world defines
    /// them. A rule returning just the backpack loss keeps each vault's
    /// default. A returned table replaces every default, and the positions it
    /// omits lose nothing.
    pub fn death_zen_losses(
        &self,
        input: DeathZenLoss,
        vaults: &[DeathVault],
        limits: Limits,
    ) -> std::result::Result<DeathZenLosses, ListenerError> {
        self.evaluate_profile(EVENT, limits, |lua| {
            let vaults = checked_vaults(vaults, limits)?;
            let listener = self.load_death_zen_loss(lua)?;
            let view = death_view(lua, input)?;
            view.set("vaults", vault_list(lua, &vaults, limits)?)?;
            seal(lua, &view, "death")?;
            limits.check()?;
            self.call_death_listener(&listener, view, |returned| {
                proposed_losses(returned, input.carried_zen, &vaults, limits)
            })
        })
    }
}

fn checked_vaults(lent: &[DeathVault], limits: Limits) -> Result<Vaults> {
    let mut vaults = Vaults::new();
    let mut has_selection = false;
    for &vault in lent {
        limits.check()?;
        let DeathVault { position, zen, .. } = vault;
        if vault.default_loss_zen > zen {
            return Err(Error::runtime(format!(
                "default loss for vault {position} exceeds zen"
            )));
        }
        if vault.selected && std::mem::replace(&mut has_selection, true) {
            return Err(Error::runtime("more than one selected vault"));
        }
        if vaults.insert(position, vault).is_some() {
            return Err(Error::runtime(format!(
                "duplicate vault position {position}"
            )));
        }
    }
    Ok(vaults)
}

fn vault_list(lua: &Lua, vaults: &Vaults, limits: Limits) -> Result<Table> {
    let list = lua.create_table()?;
    for vault in vaults.values() {
        limits.check()?;
        let view = lua.create_table()?;
        view.set("position", vault.position)?;
        view.set("zen", vault.zen)?;
        view.set("selected", vault.selected)?;
        view.set("default_loss_zen", vault.default_loss_zen)?;
        seal(lua, &view, "vault")?;
        list.push(view)?;
    }
    // Iteration reads past the last element. A misspelled field must fail the whole proposal.
    let meta = lua.create_table()?;
    meta.set(
        "__index",
        lua.create_function(|_, (_, key): (Table, Value)| match key {
            Value::Integer(_) | Value::Number(_) => Ok(Value::Nil),
            _ => Err(Error::runtime("unknown death.vaults member")),
        })?,
    )?;
    meta.set_readonly(true);
    list.set_metatable(Some(meta))?;
    list.set_readonly(true);
    Ok(list)
}

fn proposed_losses(
    mut returned: MultiValue,
    carried_zen: u32,
    vaults: &Vaults,
    limits: Limits,
) -> Result<DeathZenLosses> {
    let (carried, table) = match returned.make_contiguous() {
        [carried] => (carried, None),
        [carried, table] => (carried, Some(table)),
        _ => {
            return Err(Error::runtime(
                "on_death_zen_loss must return the carried loss and an optional vault table",
            ));
        }
    };
    let carried = amount_within(carried, "death loss in Zen", "carried_zen", carried_zen)?;
    let vaults = match table {
        Some(table) => listed_losses(plain(table, "vault losses")?, vaults, limits)?,
        None => vaults
            .values()
            .map(|vault| (vault.position, vault.default_loss_zen))
            .collect(),
    };
    Ok(DeathZenLosses { carried, vaults })
}

/// The first unknown key stops the walk, so host work stays bounded by the
/// number of lent vaults.
fn listed_losses(table: &Table, vaults: &Vaults, limits: Limits) -> Result<Vec<(u16, u32)>> {
    let mut losses: BTreeMap<u16, u32> = vaults.keys().map(|&position| (position, 0)).collect();
    table.for_each::<Value, Value>(|key, value| {
        limits.check()?;
        let position: u16 = number(&key, "vault position")?;
        let (Some(vault), Some(loss)) = (vaults.get(&position), losses.get_mut(&position)) else {
            return Err(Error::runtime(format!("unknown vault position {position}")));
        };
        let name = format!("death loss for vault {position}");
        *loss = amount_within(&value, &name, "zen", vault.zen)?;
        Ok(())
    })?;
    Ok(losses.into_iter().collect())
}
