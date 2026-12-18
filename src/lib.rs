//! MUna's first contract evaluates one starter rule per class in a fresh Luau state.
//! The host owns the catalog, validates proposed grants and publishes complete revisions.

mod module;
mod starter;

pub use mlua;
pub use module::{Error, Module, Phase};
pub use starter::{StarterArgs, declarations};

/// Version of the script contract, independent of the crate version.
pub const API: u8 = 1;

mod catalog;
mod values;
pub use catalog::{Catalog, ItemDefinition, StarterGrant};
mod player;
pub use module::{Limits, ListenerError};
pub use player::{Character, Player, Stats};
mod commands;
pub use commands::{
    CommandConfig, CommandDecision, CommandRegistry, CommandRequest, command_declarations,
};
mod reset;
pub use reset::{Points, ResetChanges, ResetDecision, reset_declarations};
