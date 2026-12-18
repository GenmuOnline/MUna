mod world;
use muna::{Points, ResetDecision, reset_declarations};
use std::time::{Duration, Instant};
use world::*;

#[test]
fn evaluates_both_documented_listeners_without_mutating_the_character() {
    let m = compile(include_str!("../examples/reset.luau"));
    let c = hero();
    let ResetDecision::Propose(changes) = m.reset(online(&c), CLASSES, limits()).unwrap() else {
        panic!()
    };
    assert_eq!(changes.level.get(), 1);
    assert_eq!(changes.cost, 5_000_000);
    assert!(changes.restore_base_stats && !changes.move_to_town);
    assert_eq!(changes.points, Points::Replace(3300));
    assert_eq!(c, hero());
    let alternate = compile(include_str!("../examples/cumulative.luau"));
    let ResetDecision::Propose(changes) = alternate.reset(online(&c), CLASSES, limits()).unwrap()
    else {
        panic!()
    };
    assert_eq!(changes.points, Points::Add(400));
    assert_eq!(changes.cost, 0);
    assert!(!changes.restore_base_stats && !changes.move_to_town);
    let mut low = hero();
    low.level = 399;
    assert_eq!(
        m.reset(online(&low), CLASSES, limits()).unwrap(),
        ResetDecision::Deny("Necesitás nivel 400.".into())
    );
    low.level = 400;
    low.resets = 100;
    assert!(matches!(
        m.reset(online(&low), CLASSES, limits()).unwrap(),
        ResetDecision::Deny(_)
    ));
}

fn script(code: &str) -> muna::Module {
    compile(&format!("MUna.on_reset(function(p,r)\n{code}\nend)"))
}

#[test]
fn optional_actions_and_denial_are_per_evaluation() {
    let c = hero();
    let module = compile(
        r#"
        local calls=0
        MUna.on_reset(function(p,r)
            calls += 1
            assert(calls==1 and not MUna.on_starter and not MUna.on_command and not ffi)
            r:set_level(10)
            if p.class == classes.dark_lord and p.vip>0 then
                r:move_to_town()
            else
                assert(p.stats.command == nil)
                return r:deny("class")
            end
        end)
    "#,
    );
    let ResetDecision::Propose(changes) = module.reset(online(&c), CLASSES, limits()).unwrap()
    else {
        panic!()
    };
    assert!(changes.move_to_town && !changes.restore_base_stats);
    assert_eq!(changes.points, Points::Keep);
    let mut elf = hero();
    elf.class = "fairy_elf".into();
    elf.stats.command = None;
    assert_eq!(
        module.reset(online(&elf), CLASSES, limits()).unwrap(),
        ResetDecision::Deny("class".into())
    );
    assert!(
        module
            .reset(online(&elf), &["dark_lord"], limits())
            .is_err()
    );
    let types = reset_declarations(CLASSES);
    for field in [
        "on_reset",
        "set_cost",
        "restore_base_stats",
        "add_points",
        "set_points",
        "move_to_town",
        "deny",
        "set_level",
        "Stats",
        "Player",
    ] {
        assert!(types.contains(field));
    }
    assert!(!types.contains("on_command") && !types.contains("on_starter"));
}

#[test]
fn failed_callbacks_never_expose_partial_changes() {
    let c = hero();
    for bad in [
        "r:set_points(0/0)",
        "r:set_points(1/0)",
        "r:add_points('2')",
        "r:add_points(-1)",
        "r:add_points(0.5)",
        "r:set_cost(4294967296)",
        "r:set_cost(1) r:set_cost(2)",
        "r:set_points(2) r:add_points(1)",
        "r:move_to_town(1)",
        "r:restore_base_stats() r:restore_base_stats()",
        "r:move_to_town() r:move_to_town()",
        "r:set_level(2)",
        "r.set_cost({},1)",
        "r:deny('')",
        "r:deny('no') r:set_cost(0)",
        "r:set_points(300) error('late error')",
        "return true",
        "return nil",
        "return {points=10}",
        "r.set_cost=nil",
        "p.zen=0",
        "p.stats.strength=1",
        "MUna.on_reset(function()end)",
    ] {
        let source = format!("r:set_level(1) {bad}");
        assert!(
            script(&source)
                .reset(online(&c), CLASSES, limits())
                .is_err(),
            "{bad}"
        );
    }
    for bad in [
        "",
        "r:set_level(0)",
        "r:set_level(65536)",
        "r:set_level(1,2)",
    ] {
        assert!(
            script(bad).reset(online(&c), CLASSES, limits()).is_err(),
            "{bad}"
        );
    }
    for src in [
        "",
        "MUna.on_reset(1)",
        "MUna.on_reset(function()end) MUna.on_reset(function()end)",
        "MUna.on_command('x',function() end)",
    ] {
        assert!(
            compile(src).reset(online(&c), CLASSES, limits()).is_err(),
            "{src}"
        );
    }
    assert_eq!(c, hero());
}

#[test]
fn interrupts_a_listener_and_runs_the_next_call_cleanly() {
    let m = script("r:set_level(1) while true do end");
    let mut l = limits();
    l.deadline = Instant::now() + Duration::from_millis(150);
    let error = m.reset(online(&hero()), CLASSES, l).unwrap_err();
    assert!(error.message.contains("time limit exceeded"), "{error}");
    assert_eq!(error.event, "on_reset");
    let err = script("error('bad rule')")
        .reset(online(&hero()), CLASSES, limits())
        .unwrap_err();
    assert!(
        err.message.contains("test.luau:2") && err.message.contains("bad rule"),
        "{err}"
    );
    assert!(
        script("r:set_level(1)")
            .reset(online(&hero()), CLASSES, limits())
            .is_ok()
    );
}
