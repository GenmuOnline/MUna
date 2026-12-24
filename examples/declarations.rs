//! Print a single editor profile for the bundled examples.
use std::process::ExitCode;

fn main() -> ExitCode {
    let classes = &["dark_lord", "fairy_elf"];
    let items = &["kris", "ring_of_warrior_40", "ring_of_warrior_80"];
    let rewards = &["ancient", "weapons"];
    let box_tables = &["festival"];
    let profile = match std::env::args().nth(1).as_deref() {
        Some("starter") => muna::declarations(classes, items),
        Some("commands") => muna::command_declarations(classes),
        Some("move") => muna::move_command_declarations(classes),
        Some("post-price") => muna::post_price_declarations().to_owned(),
        Some("vault-fee") => muna::vault_fee_declarations().to_owned(),
        Some("death-zen-loss") => muna::death_zen_loss_declarations().to_owned(),
        Some("death-zen-vaults") => muna::death_zen_vault_declarations().to_owned(),
        Some("monster-experience") => muna::monster_experience_declarations(classes),
        Some("stat-points") => muna::stat_points_declarations(classes),
        Some("chat") => {
            let profile =
                muna::ChatProfile::new(&[(muna::ChatChannel::Whisper, &["Default", "Cyan"])])
                    .expect("valid example chat palette");
            muna::chat_declarations(&profile)
        }
        Some("reset") => muna::reset_declarations(classes),
        Some("rewards") => muna::reward_declarations(items, rewards),
        Some("boxes") => muna::box_declarations(items, box_tables, &["festival"]),
        _ => {
            eprintln!(
                "Usage: cargo run --example declarations -- <starter|commands|move|post-price|vault-fee|death-zen-loss|death-zen-vaults|monster-experience|stat-points|chat|reset|rewards|boxes>"
            );
            return ExitCode::FAILURE;
        }
    };
    print!("{profile}");
    ExitCode::SUCCESS
}
