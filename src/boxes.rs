//! A box listener prepares edits to one opening. The host owns the tables and
//! checks the final distribution before drawing or consuming the box.
use crate::{
    Limits, ListenerError, Module,
    proposals::{
        Opaque, item_declarations, item_references, reference_key, references, reject_values,
    },
    values::{insert, method, seal},
};
use mlua::{Error, Lua, Result, Table, Value};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

const EVENT: &str = "on_box_open";

/// Per-box mode resolved by the host from its world configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxMode {
    Absolute,
    Grouped,
}

/// Validated keys of one table, using its configured representation.
#[derive(Clone, Copy, Debug)]
pub enum BoxTable<'a> {
    Percentages(&'a BTreeSet<&'a str>),
    Weights(&'a BTreeSet<&'a str>),
}

/// Metadata for the selected box. Full tables and their values stay with the host.
pub struct BoxTables<'a> {
    pub mode: BoxMode,
    pub base: BoxTable<'a>,
    pub variants: BTreeMap<&'a str, BoxTable<'a>>,
}

/// The authorized snapshot for an opening.
#[derive(Clone, Copy, Debug, Default)]
pub struct BoxContext<'a> {
    /// Only the event keys authorized for this opening.
    pub events: &'a [(&'a str, bool)],
    pub is_vip: bool,
}

/// The replacement value for an existing entry in the effective table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoxEntryAdjustment {
    ChancePercent(f64),
    Weight(f64),
}

/// Owned edits for one invocation. Validate the resulting distribution and its
/// rewards against the active revision before drawing and committing an opening.
#[derive(Debug, Default, PartialEq)]
pub struct BoxProposal {
    /// A named variant when chosen, otherwise the box's TOML base.
    pub table: Option<String>,
    /// A factor to apply to the selected table's grouped item chance.
    pub item_chance_multiplier: Option<f64>,
    /// Replacement values keyed by the item definition in the selected table.
    pub entries: BTreeMap<String, BoxEntryAdjustment>,
}

impl BoxContext<'_> {
    fn lend(self, lua: &Lua, limits: Limits) -> Result<Table> {
        let events = lua.create_table()?;
        for &(key, active) in self.events {
            limits.check()?;
            let event = lua.create_table()?;
            event.set("active", active)?;
            seal(lua, &event, "box event")?;
            insert(&events, key, event)?;
        }
        seal(lua, &events, "context.events")?;

        let context = lua.create_table()?;
        context.set("events", events)?;
        context.set("is_vip", self.is_vip)?;
        seal(lua, &context, "context")?;
        Ok(context)
    }
}

struct Draft<'a> {
    selected: BoxTable<'a>,
    proposal: BoxProposal,
}

impl<'a> Draft<'a> {
    fn select(&mut self, key: String, table: BoxTable<'a>) -> Result<()> {
        if self.proposal.table.is_some() {
            return Err(Error::runtime("loot table already selected"));
        }
        if self.proposal.item_chance_multiplier.is_some() || !self.proposal.entries.is_empty() {
            return Err(Error::runtime(
                "select the loot table before making adjustments",
            ));
        }
        self.selected = table;
        self.proposal.table = Some(key);
        Ok(())
    }

    fn multiply(&mut self, value: &Value, mode: BoxMode) -> Result<()> {
        if mode != BoxMode::Grouped {
            return Err(Error::runtime("multiply_item_chance requires grouped mode"));
        }
        let factor = finite(value, "item chance multiplier")?;
        let next = self.proposal.item_chance_multiplier.unwrap_or(1.0) * factor;
        if factor < 0.0 || !next.is_finite() {
            return Err(Error::runtime(
                "item chance multiplier must remain finite and nonnegative",
            ));
        }
        self.proposal.item_chance_multiplier = Some(next);
        Ok(())
    }

    fn adjust(&mut self, key: String, adjustment: BoxEntryAdjustment, mode: BoxMode) -> Result<()> {
        let entries = match (self.selected, adjustment) {
            (BoxTable::Percentages(entries), BoxEntryAdjustment::ChancePercent(_)) => entries,
            (BoxTable::Weights(entries), BoxEntryAdjustment::Weight(_))
                if mode == BoxMode::Grouped =>
            {
                entries
            }
            _ => {
                return Err(Error::runtime(
                    "adjustment incompatible with the selected table",
                ));
            }
        };
        if !entries.contains(key.as_str()) {
            return Err(Error::runtime(format!(
                "item {key:?} is absent from the selected loot table"
            )));
        }
        self.proposal.entries.insert(key, adjustment);
        Ok(())
    }
}

fn finite(value: &Value, name: &str) -> Result<f64> {
    match value {
        Value::Integer(n) => Ok(*n as f64),
        Value::Number(n) if n.is_finite() => Ok(*n),
        _ => Err(Error::runtime(format!("{name} must be a finite number"))),
    }
}

fn chance_percent(value: &Value) -> Result<BoxEntryAdjustment> {
    let chance = finite(value, "chance_percent")?;
    if !(0.0..=100.0).contains(&chance) {
        return Err(Error::runtime("chance_percent must be between 0 and 100"));
    }
    Ok(BoxEntryAdjustment::ChancePercent(chance))
}

fn weight(value: &Value) -> Result<BoxEntryAdjustment> {
    let weight = finite(value, "weight")?;
    if weight <= 0.0 {
        return Err(Error::runtime("weight must be positive"));
    }
    Ok(BoxEntryAdjustment::Weight(weight))
}

impl Module {
    /// Evaluate one opening using validated item keys and box tables from the
    /// selected world. The host owns the distribution, RNG, instance identity,
    /// consumption, result recording and retries.
    ///
    /// Before publishing a candidate, evaluate each configured box rule with
    /// its actual variants and authorized event keys under representative event
    /// and VIP states. Validate and discard the dry-run proposals without drawing
    /// or consuming anything. Keep the active revision if any check fails.
    pub fn on_box_open(
        &self,
        item_keys: &[&str],
        tables: &BoxTables<'_>,
        context: BoxContext<'_>,
        limits: Limits,
    ) -> std::result::Result<BoxProposal, ListenerError> {
        self.evaluate_proposal(EVENT, limits, |lua, scope, listener| {
            let (items, item_keys) = item_references(lua, scope, item_keys, limits)?;
            let (variants, table_keys) = references(
                lua,
                scope,
                "loot.tables",
                tables.variants.keys().copied(),
                limits,
            )?;
            let draft = RefCell::new(Draft {
                selected: tables.base,
                proposal: BoxProposal::default(),
            });
            let instance = scope.create_userdata(Opaque)?;
            lua.scope(|call| {
                let loot = lua.create_table()?;
                loot.set("tables", variants)?;
                let draft = &draft;
                method(call, &loot, "use_table", move |args| {
                    let [reference] = args else {
                        return Err(Error::runtime("use_table expects one table reference"));
                    };
                    let key = reference_key(&table_keys, reference, "a variant of this box")?;
                    let table = tables
                        .variants
                        .get(key.as_str())
                        .copied()
                        .ok_or_else(|| Error::runtime("missing variant of this box"))?;
                    draft.borrow_mut().select(key, table)
                })?;
                method(call, &loot, "multiply_item_chance", move |args| {
                    let [factor] = args else {
                        return Err(Error::runtime("multiply_item_chance expects one factor"));
                    };
                    draft.borrow_mut().multiply(factor, tables.mode)
                })?;
                for (verb, decode) in [
                    (
                        "set_chance_percent",
                        chance_percent as fn(&Value) -> Result<BoxEntryAdjustment>,
                    ),
                    ("set_weight", weight),
                ] {
                    let keys = item_keys.clone();
                    method(call, &loot, verb, move |args| {
                        let [item, value] = args else {
                            return Err(Error::runtime(format!(
                                "{verb} expects an item and a value"
                            )));
                        };
                        let key = reference_key(&keys, item, "an item definition")?;
                        draft.borrow_mut().adjust(key, decode(value)?, tables.mode)
                    })?;
                }
                seal(lua, &loot, "loot")?;
                let context = context.lend(lua, limits)?;
                limits.check()?;
                reject_values(listener.call((instance, loot, items, context))?, EVENT)
            })?;
            Ok(draft.into_inner().proposal)
        })
    }
}

/// Generate the dedicated box profile using the host's item, variant and event keys.
pub fn box_declarations(items: &[&str], variants: &[&str], events: &[&str]) -> String {
    let mut out = item_declarations(items);
    crate::starter::catalog(&mut out, "LootTables", variants, "LootTable");
    crate::starter::catalog(&mut out, "BoxEvents", events, "BoxEvent");
    out.push_str(include_str!("boxes.d.luau"));
    out
}
