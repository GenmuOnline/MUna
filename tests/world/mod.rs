use muna::{Character, Limits, Module, Player, Stats};
use std::time::{Duration, Instant};
pub const CLASSES: &[&str] = &["dark_lord", "fairy_elf"];
pub fn limits() -> Limits {
    Limits {
        memory_bytes: (4 << 20).try_into().unwrap(),
        deadline: Instant::now() + Duration::from_secs(3),
    }
}
pub fn compile(s: &str) -> Module {
    Module::compile("test.luau", s, limits().deadline).unwrap()
}
pub fn hero() -> Character {
    Character {
        name: "Aster".into(),
        class: "dark_lord".into(),
        level: 400,
        zen: 8_000_000,
        resets: 10,
        vip: 1,
        unspent_points: 120,
        stats: Stats {
            strength: 123,
            agility: 24,
            vitality: 25,
            energy: 26,
            command: Some(30),
        },
    }
}
pub fn online(c: &Character) -> Player<'_> {
    Player {
        character: c,
        world: 3,
    }
}
