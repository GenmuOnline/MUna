//! Run with cargo run --locked --example listeners. No network or database.
use muna::{
    Character, CommandConfig, CommandDecision, CommandRegistry, Limits, Module, Player, Stats,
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
    assert_eq!(character.zen, 8_000_000);
    Ok(())
}
