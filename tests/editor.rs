//! A type referenced by a listener signature can still be local to the
//! definition file. Scripts need exported aliases to annotate callbacks.
use muna::{command_declarations, declarations, post_price_declarations, reset_declarations};
use std::collections::BTreeSet;

fn assert_profile(profile: &str, hook: &str, names: &[&str]) {
    let exported = profile
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("export type "))
        .filter_map(|alias| alias.split_once(" ="))
        .map(|(name, _)| name)
        .collect::<BTreeSet<_>>();
    assert_eq!(exported, names.iter().copied().collect(), "{profile}");

    let hooks = profile
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("read on_"))
        .filter_map(|field| field.split_once(':'))
        .map(|(name, _)| name)
        .collect::<Vec<_>>();
    assert_eq!(hooks, [hook], "{profile}");
}

#[test]
fn command_scripts_can_name_their_callback_types() {
    let profile = command_declarations(&["dark_lord"]);
    assert_profile(
        &profile,
        "command",
        &[
            "CharacterClass",
            "Stats",
            "Character",
            "Player",
            "Classes",
            "CommandDecision",
            "PlayerCommand",
            "CommandHandler",
            "CommandOptions",
        ],
    );
}

#[test]
fn reset_scripts_can_name_their_callback_types() {
    let profile = reset_declarations(&["fairy_elf"]);
    assert_profile(
        &profile,
        "reset",
        &[
            "CharacterClass",
            "Stats",
            "Character",
            "Player",
            "Classes",
            "Reset",
        ],
    );
}

#[test]
fn starter_scripts_can_name_their_callback_types() {
    let profile = declarations(&["dark_lord"], &["kris"]);
    assert_profile(
        &profile,
        "starter",
        &[
            "CharacterClass",
            "ItemDefinition",
            "StarterOptions",
            "StarterSettings",
            "StarterKit",
            "Classes",
            "Items",
        ],
    );
}

#[test]
fn post_price_scripts_can_name_their_callback_types() {
    assert_profile(
        post_price_declarations(),
        "post_price",
        &["PostPriceSender", "PostPriceContext"],
    );
}
