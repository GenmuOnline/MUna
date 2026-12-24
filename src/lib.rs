//! Isolated Luau rules over scoped Rust views.
//!
//! - [Module::prepare_kit] borrows classes and item definitions for one class.
//! - [CommandRegistry] resolves aliases before the host checks permissions.
//! - [Module::reset] prepares an in-game reset for a command or NPC.
//! - [Module::post_price] computes a publication price in Zen.
//! - [Module::vault_withdrawal_fee] quotes a vault withdrawal fee in Zen.
//! - [Module::death_zen_loss] computes the carried Zen lost on a death by a monster.
//! - [Module::death_zen_losses] also computes the losses of the vaults the host lends.
//! - [Module::monster_experience] proposes the base experience of one monster kill.
//! - [Module::stat_points] decides the attribute points of a level reached.
//! - [Module::prepare_chat] validates a world profile for chat presentation.
//! - [Module::on_win] proposes a prize for a confirmed winner.
//! - [Module::on_box_open] proposes table edits for one opening.
//!
//! The host validates proposals against its world and owns all effects.
//! The original [Module::run] entry point still exposes only starter hooks.

mod boxes;
mod catalog;
mod chat;
mod commands;
mod death_zen_loss;
mod death_zen_vaults;
mod module;
mod monster_experience;
mod player;
mod post_price;
mod proposals;
mod reset;
mod rewards;
mod starter;
mod stat_points;
mod values;
mod vault_fee;

pub use boxes::{
    BoxContext, BoxEntryAdjustment, BoxMode, BoxProposal, BoxTable, BoxTables, box_declarations,
};
pub use catalog::{Catalog, ItemDefinition, StarterGrant};
pub use chat::{
    ChatChannel, ChatColor, ChatPresentation, ChatProfile, ChatProfileError, ChatSender,
    PreparedChat, chat_declarations,
};
pub use commands::{
    CommandConfig, CommandDecision, CommandRegistry, CommandRequest, MOVE_PERMISSION, MoveContext,
    MoveDecision, MoveDestination, command_declarations, move_command_declarations,
};
pub use death_zen_loss::{DeathZenLoss, death_zen_loss_declarations};
pub use death_zen_vaults::{DeathVault, DeathZenLosses, death_zen_vault_declarations};
pub use mlua;
pub use module::{Error, Limits, ListenerError, Module, Phase};
pub use monster_experience::{
    ExperienceContributor, ExperienceDivision, ExperienceMember, ExperienceRecipient,
    ExperienceRoll, ExperienceShare, MonsterExperience, MonsterExperienceProposal,
    monster_experience_declarations,
};
pub use player::{Character, GmContext, Player, Stats};
pub use post_price::{PostPriceContext, post_price_declarations};
pub use reset::{Points, ResetChanges, ResetDecision, reset_declarations};
pub use rewards::{RewardProposal, RewardSettings, RewardSource, reward_declarations};
pub use starter::{StarterArgs, declarations};
pub use stat_points::{StatLevelUp, stat_points_declarations};
pub use vault_fee::{VaultWithdrawalFee, VaultWithdrawalKind, vault_fee_declarations};

/// Version of the original starter contract, independent of the crate version.
pub const API: u8 = 1;
