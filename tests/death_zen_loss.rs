use std::{
    num::NonZeroUsize,
    time::{Duration, Instant},
};

use muna::{DeathZenLoss, Limits, ListenerError, Module, death_zen_loss_declarations};

fn limits() -> Limits {
    Limits {
        memory_bytes: NonZeroUsize::new(4 * 1024 * 1024).unwrap(),
        deadline: Instant::now() + Duration::from_secs(5),
    }
}

fn death() -> DeathZenLoss {
    DeathZenLoss {
        level: 220,
        reputation: 3,
        map_number: 2,
        carried_zen: 1_000,
        default_loss_zen: 30,
    }
}

fn module(text: &str) -> Module {
    Module::compile("death_zen_loss.luau", text, limits().deadline).unwrap()
}

fn formula(body: &str) -> Module {
    module(&format!(
        "MUna.on_death_zen_loss(function(death) {body} end)"
    ))
}

fn loss(rule: &Module, input: DeathZenLoss) -> Result<u32, ListenerError> {
    rule.death_zen_loss(input, limits())
}

fn assert_rejected(error: ListenerError, reason: &str, case: &str) {
    assert_eq!(error.module, "death_zen_loss.luau", "{case}: {error}");
    assert_eq!(error.event, "on_death_zen_loss", "{case}: {error}");
    assert!(error.message.contains(reason), "{case}: {error}");
}

#[test]
fn the_operator_example_keeps_the_default_loss() {
    let rule = module(include_str!("../examples/death_zen_loss.luau"));
    rule.validate_death_zen_loss(limits()).unwrap();
    assert_eq!(loss(&rule, death()).unwrap(), 30);
}

#[test]
fn a_rule_reads_every_fact_of_the_death() {
    let rule = formula(
        "assert(death.level == 220 and death.reputation == 3 and death.map_number == 2) \
         assert(death.carried_zen == 1000 and death.default_loss_zen == 30) return 45",
    );
    assert_eq!(loss(&rule, death()).unwrap(), 45);
}

#[test]
fn a_rule_can_take_nothing_or_all_the_carried_zen() {
    assert_eq!(loss(&formula("return 0"), death()).unwrap(), 0);
    assert_eq!(
        loss(&formula("return death.carried_zen"), death()).unwrap(),
        1_000
    );
    let richest = DeathZenLoss {
        level: u16::MAX,
        reputation: u8::MAX,
        map_number: u16::MAX,
        carried_zen: u32::MAX,
        default_loss_zen: u32::MAX,
    };
    assert_eq!(
        loss(&formula("return death.default_loss_zen"), richest).unwrap(),
        u32::MAX
    );
    let broke = DeathZenLoss {
        carried_zen: 0,
        default_loss_zen: 0,
        ..death()
    };
    assert_eq!(
        loss(&formula("return death.default_loss_zen"), broke).unwrap(),
        0
    );
}

#[test]
fn invalid_results_and_access_produce_no_loss() {
    for (body, reason) in [
        ("return -1", "invalid unsigned integer"),
        ("return 1.5", "invalid unsigned integer"),
        ("return '7'", "invalid unsigned integer"),
        ("return nil", "invalid unsigned integer"),
        ("return 0/0", "invalid unsigned integer"),
        ("return 1/0", "invalid unsigned integer"),
        ("return", "must return one loss"),
        ("return 0, 1", "must return one loss"),
        ("return 1001", "exceeds carried_zen"),
        ("death.carried_zen = 5000 return 5000", "readonly"),
        ("death.vault_zen = 1 return 0", "readonly"),
        ("return death.vault_zen", "unknown death.vault_zen"),
        ("error('sin cobro')", "sin cobro"),
    ] {
        let rule = formula(body);
        rule.validate_death_zen_loss(limits()).unwrap();
        assert_rejected(loss(&rule, death()).unwrap_err(), reason, body);
    }
}

#[test]
fn an_invalid_result_names_the_source_line() {
    let rule = module("\nMUna.on_death_zen_loss(function() return -1 end)");
    assert_rejected(
        loss(&rule, death()).unwrap_err(),
        "death_zen_loss.luau:2",
        "line",
    );
}

#[test]
fn invalid_registration_is_rejected_before_and_during_evaluation() {
    let twice = "local f = function() return 0 end \
                 MUna.on_death_zen_loss(f) MUna.on_death_zen_loss(f)";
    for (text, reason) in [
        ("", "missing on_death_zen_loss"),
        (twice, "duplicate on_death_zen_loss"),
        ("MUna.on_death_zen_loss()", "expects one function"),
        ("MUna.on_death_zen_loss(7)", "expects one function"),
        (
            "MUna.on_death_zen_loss(function() return 0 end, 1)",
            "expects one function",
        ),
        (
            "MUna.on_death_zen_loss(function() return 0 end) return 1",
            "must not return values",
        ),
        (
            "MUna.on_vault_withdrawal_fee(function() return 0 end)",
            "nil",
        ),
    ] {
        let rule = module(text);
        let rejected = rule.validate_death_zen_loss(limits()).unwrap_err();
        assert_rejected(rejected, reason, text);
        assert_rejected(loss(&rule, death()).unwrap_err(), reason, text);
    }
}

#[test]
fn the_callback_cannot_register_again() {
    let rule = formula("MUna.on_death_zen_loss(function() return 0 end) return 0");
    rule.validate_death_zen_loss(limits()).unwrap();
    assert_rejected(
        loss(&rule, death()).unwrap_err(),
        "destructed",
        "late registration",
    );
}

#[test]
fn an_expired_deadline_rejects_validation_and_evaluation() {
    let expired = Limits {
        deadline: Instant::now(),
        ..limits()
    };
    let rule = formula("return 0");
    assert_rejected(
        rule.validate_death_zen_loss(expired).unwrap_err(),
        "time limit exceeded",
        "validate",
    );
    assert_rejected(
        rule.death_zen_loss(death(), expired).unwrap_err(),
        "time limit exceeded",
        "evaluate",
    );
}

#[test]
fn an_endless_rule_is_interrupted() {
    let rule = formula("while true do end");
    let short = Limits {
        deadline: Instant::now() + Duration::from_millis(100),
        ..limits()
    };
    assert_rejected(
        rule.death_zen_loss(death(), short).unwrap_err(),
        "time limit exceeded",
        "loop",
    );
}

#[test]
fn a_rule_cannot_exceed_its_memory_budget() {
    let rule = formula("local all = {} while true do all[#all + 1] = { 1, 2, 3 } end");
    assert_rejected(loss(&rule, death()).unwrap_err(), "memory", "allocation");
}

#[test]
fn each_call_starts_without_state_from_earlier_calls() {
    let rule = module(
        "local calls = 0 \
         MUna.on_death_zen_loss(function(death) \
             calls += 1 \
             assert(death.level ~= 1, 'rechazado') \
             return calls \
         end)",
    );
    assert_eq!(loss(&rule, death()).unwrap(), 1);
    assert_eq!(loss(&rule, death()).unwrap(), 1);
    let rejected = DeathZenLoss {
        level: 1,
        ..death()
    };
    assert_rejected(loss(&rule, rejected).unwrap_err(), "rechazado", "level 1");
    assert_eq!(loss(&rule, death()).unwrap(), 1);
}

#[test]
fn the_editor_profile_exposes_only_the_death_hook() {
    let profile = death_zen_loss_declarations();
    assert!(profile.contains("export type DeathZenLoss = {"));
    for field in [
        "level",
        "reputation",
        "map_number",
        "carried_zen",
        "default_loss_zen",
    ] {
        assert!(
            profile.contains(&format!("read {field}: number,")),
            "{field}"
        );
    }
    let hooks = profile.matches("read on_").count();
    assert_eq!(hooks, 1, "{profile}");
    assert!(
        profile.contains("read on_death_zen_loss: (callback: (death: DeathZenLoss) -> number)")
    );
}

#[test]
fn a_rule_cannot_hide_an_impossible_backpack_default() {
    let input = DeathZenLoss {
        carried_zen: 29,
        ..death()
    };
    assert_rejected(
        loss(&formula("return 0"), input).unwrap_err(),
        "default_loss_zen exceeds carried_zen",
        "invalid host input",
    );
}
