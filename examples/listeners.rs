//! Run with cargo run --locked --example listeners. No network or database.
use muna::{
    Character, CommandConfig, CommandDecision, CommandRegistry, Limits, Module, Player,
    PostPriceContext, Stats, VaultWithdrawalFee, VaultWithdrawalKind,
};
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let limits = Limits {
        memory_bytes: (4 << 20).try_into()?,
        deadline: Instant::now() + Duration::from_secs(2),
    };
    let classes = &["dark_lord", "fairy_elf"];
    let commands = Module::compile(
        "commands.luau",
        include_str!("commands.luau"),
        limits.deadline,
    )?;
    let reset = Module::compile("reset.luau", include_str!("reset.luau"), limits.deadline)?;
    let registry = CommandRegistry::prepare(
        &[&commands],
        classes,
        CommandConfig {
            reserved: &["shutdown"],
            disabled: &["post"],
            ..Default::default()
        },
        limits,
    )?;
    let character = Character {
        name: "Aster".into(),
        class: "dark_lord".into(),
        level: 400,
        resets: 10,
        zen: 8_000_000,
        vip: 0,
        unspent_points: 120,
        stats: Stats {
            strength: 123,
            agility: 30,
            vitality: 20,
            energy: 20,
            command: Some(25),
        },
    };
    let player = Player {
        character: &character,
        world: 1,
    };
    for input in ["/lvl", "/rr ahora", "/rr"] {
        let Some(request) = registry.resolve(input) else {
            continue;
        };
        // In a live host, authorize the canonical command against the session here.
        let name = request.name().to_owned();
        println!("{input} -> {name}");
        match request.execute(player, limits)? {
            CommandDecision::Allow if name == "reset" => {
                // An NPC would ask the same module. No proposal is committed here.
                println!("{:?}", reset.reset(player, classes, limits)?);
            }
            other => println!("{other:?}"),
        }
    }
    let prices = Module::compile(
        "post_price.luau",
        include_str!("post_price.luau"),
        limits.deadline,
    )?;
    prices.validate_post_price(limits)?;
    let price = prices.post_price(
        PostPriceContext {
            sender_level: character.level,
            recent_posts: 2,
            window_seconds: 60,
            max_zen: 50_000,
        },
        limits,
    )?;
    assert_eq!(price, 9_000);
    println!("/post: {price} Zen");

    let vault_fee = Module::compile(
        "vault_fee.luau",
        include_str!("vault_fee.luau"),
        limits.deadline,
    )?;
    vault_fee.validate_vault_withdrawal_fee(limits)?;
    let withdrawal = VaultWithdrawalFee {
        level: character.level,
        has_pin: true,
        kind: VaultWithdrawalKind::Item,
        default_fee_zen: 1_000,
        max_zen: 50_000,
    };
    let item_fee = vault_fee.vault_withdrawal_fee(withdrawal, limits)?;
    let zen_fee = vault_fee.vault_withdrawal_fee(
        VaultWithdrawalFee {
            kind: VaultWithdrawalKind::Zen,
            ..withdrawal
        },
        limits,
    )?;
    assert_eq!(item_fee, 0);
    assert_eq!(zen_fee, 1_000);
    println!("Vault withdrawal (item): {item_fee} Zen");
    println!("Vault withdrawal (Zen): {zen_fee} Zen");
    assert_eq!(character.zen, 8_000_000);
    Ok(())
}
