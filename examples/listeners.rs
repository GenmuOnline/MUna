//! Run with cargo run --locked --example listeners. No network or database.
use muna::{
    Character, CommandConfig, CommandDecision, CommandRegistry, ExperienceContributor,
    ExperienceDivision, ExperienceMember, ExperienceRecipient, Limits, Module, MonsterExperience,
    Player, PostPriceContext, StatLevelUp, Stats, VaultWithdrawalFee, VaultWithdrawalKind,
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

    monster_experience(classes)?;
    stat_points(classes)
}

fn monster_experience(classes: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    // Each preparation and each call gets its own absolute deadline.
    let limits = || -> Result<Limits, std::num::TryFromIntError> {
        Ok(Limits {
            memory_bytes: (4 << 20).try_into()?,
            deadline: Instant::now() + Duration::from_secs(2),
        })
    };
    let preparation = limits()?;
    let rule = Module::compile(
        "monster_experience.luau",
        include_str!("monster_experience.luau"),
        preparation.deadline,
    )?;
    rule.validate_monster_experience(preparation)?;
    // A Bull Fighter of level 6 and 120 life, killed by a lone player of level 1
    // who dealt all the damage.
    let contributions = [ExperienceContributor {
        member: ExperienceMember {
            recipient: ExperienceRecipient(1.try_into()?),
            level: 1.try_into()?,
            class: "dark_lord",
        },
        damage: 120.try_into()?,
    }];
    let kill = MonsterExperience {
        monster_level: 6,
        monster_max_life: 120.try_into()?,
        finisher_level: 1.try_into()?,
        contributions: &contributions,
        division: ExperienceDivision::Individual,
    };
    // A live host draws from its own die. The trial rule asks for no roll.
    let proposal = rule.monster_experience(&kill, classes, |_| 0, limits()?)?;
    assert_eq!(proposal.shares[0].base_experience, 24);
    println!("Monster experience: {proposal:?}");
    Ok(())
}

fn stat_points(classes: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    let limits = || -> Result<Limits, std::num::TryFromIntError> {
        Ok(Limits {
            memory_bytes: (4 << 20).try_into()?,
            deadline: Instant::now() + Duration::from_secs(2),
        })
    };
    let preparation = limits()?;
    let rule = Module::compile(
        "stat_points.luau",
        include_str!("stat_points.luau"),
        preparation.deadline,
    )?;
    rule.validate_stat_points(preparation)?;
    // A Dark Lord who reaches level 221 with seven points in the host's table.
    let level_up = StatLevelUp {
        class: "dark_lord",
        level: 221.try_into()?,
        default_points: 7,
    };
    let points = rule.stat_points(&level_up, classes, 100, limits()?)?;
    assert_eq!(points, 8);
    println!("Stat points at level 221: {points}");
    Ok(())
}
