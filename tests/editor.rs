//! A type referenced by a listener signature can still be local to the
//! definition file. Scripts need exported aliases to annotate callbacks.
use muna::{command_declarations, declarations, reset_declarations};

fn exports(profile: &str, names: &[&str]) {
    for name in names {
        let prefix = format!("export type {name} =");
        assert!(
            profile.lines().any(|line| line.starts_with(&prefix)),
            "listener scripts cannot name {name}"
        );
    }
}

#[test]
fn command_scripts_can_name_their_callback_types() {
    let profile = command_declarations(&["dark_lord"]);
    exports(&profile, &["Player", "PlayerCommand", "CommandDecision"]);
    assert!(!profile.contains("type Reset ="));
}

#[test]
fn reset_scripts_can_name_their_callback_types() {
    let profile = reset_declarations(&["fairy_elf"]);
    exports(&profile, &["Player", "Reset"]);
    assert!(!profile.contains("type PlayerCommand ="));
}

#[test]
fn starter_scripts_can_name_their_callback_types() {
    let profile = declarations(&["dark_lord"], &["kris"]);
    exports(
        &profile,
        &["StarterKit", "Items", "Classes", "ItemDefinition"],
    );
    assert!(!profile.contains("type Player ="));
}
