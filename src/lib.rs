//! Isolated Luau rules over scoped Rust views.
//!
//! - [Module::prepare_kit] borrows classes and item definitions for one class.
//! - [CommandRegistry] resolves aliases before the host checks permissions.
//! - [Module::reset] prepares an in-game reset for a command or NPC.
//!
//! The host validates proposals against its world and owns all effects.
//! The original [Module::run] entry point still exposes only starter hooks.

mod catalog;
mod commands;
mod module;
mod player;
mod reset;
mod starter;
mod values;

pub use catalog::{Catalog, ItemDefinition, StarterGrant};
pub use commands::{
    CommandConfig, CommandDecision, CommandRegistry, CommandRequest, MOVE_PERMISSION, MoveContext,
    MoveDecision, MoveDestination, command_declarations, move_command_declarations,
};
pub use mlua;
pub use module::{Error, Limits, ListenerError, Module, Phase};
pub use player::{Character, GmContext, Player, Stats};
pub use reset::{Points, ResetChanges, ResetDecision, reset_declarations};
pub use starter::{StarterArgs, declarations};

/// Version of the original starter contract, independent of the crate version.
pub const API: u8 = 1;
