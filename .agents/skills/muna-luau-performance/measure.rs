//! Local probe for the repository's /rr fixture. Run as described in SKILL.md.
#[path = "../../../tests/world/mod.rs"]
mod world;

use muna::{CommandDecision, CommandRegistry, Points, ResetDecision};
use std::time::{Duration, Instant};
use world::{CLASSES, compile, hero, limits, online};

fn report(label: &str, mut samples: Vec<Duration>) {
    samples.sort_unstable();
    let percentile = |p: usize| samples[(samples.len() * p).div_ceil(100) - 1];
    println!(
        "{label}: p50 {:?}, p99 {:?}",
        percentile(50),
        percentile(99)
    );
}

fn main() {
    let commands = compile(include_str!("../../../examples/commands.luau"));
    let reset = compile(include_str!("../../../examples/reset.luau"));
    let registry =
        CommandRegistry::prepare(&[&commands], CLASSES, Default::default(), limits()).unwrap();
    let character = hero();
    let player = online(&character);
    let mut filter_times = Vec::new();
    let mut policy_times = Vec::new();

    for i in 0..1_020 {
        let request = registry.resolve("/rr").unwrap();
        assert_eq!(request.name(), "reset");
        // This fixture assumes an authorized player. No real session is involved.
        let budget = limits();
        let start = Instant::now();
        let decision = request.execute(player, budget).unwrap();
        let filter = start.elapsed();
        assert_eq!(decision, CommandDecision::Allow);

        let start = Instant::now();
        let result = reset.reset(player, CLASSES, budget).unwrap();
        let policy = start.elapsed();
        let ResetDecision::Propose(change) = result else {
            panic!("expected a reset proposal")
        };
        assert_eq!(change.points, Points::Replace(3_300));
        assert_eq!(change.cost, 5_000_000);
        assert_eq!(change.level.get(), 1);
        assert!(change.restore_base_stats && !change.move_to_town);
        if i >= 20 {
            filter_times.push(filter);
            policy_times.push(policy);
        }
    }
    assert_eq!(character, hero());
    report("CommandRequest::execute", filter_times);
    report("Module::reset", policy_times);
}
