use std::{
    num::NonZeroUsize,
    time::{Duration, Instant},
};

use muna::{
    DeathVault, DeathZenLoss, DeathZenLosses, Limits, ListenerError, Module,
    death_zen_loss_declarations, death_zen_vault_declarations,
};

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

fn vault(position: u16, zen: u32, selected: bool, default_loss_zen: u32) -> DeathVault {
    DeathVault {
        position,
        zen,
        selected,
        default_loss_zen,
    }
}

/// Deliberately unordered, as a host may lend them.
fn vaults() -> [DeathVault; 3] {
    [
        vault(2, 90_000, true, 20),
        vault(0, 50_000, false, 10),
        vault(1, 70_000, false, 0),
    ]
}

fn losses(carried: u32, vaults: &[(u16, u32)]) -> DeathZenLosses {
    DeathZenLosses {
        carried,
        vaults: vaults.to_vec(),
    }
}

fn module(text: &str) -> Module {
    Module::compile("death_zen_vaults.luau", text, limits().deadline).unwrap()
}

fn formula(body: &str) -> Module {
    module(&format!(
        "MUna.on_death_zen_loss(function(death) {body} end)"
    ))
}

fn evaluate(rule: &Module) -> Result<DeathZenLosses, ListenerError> {
    rule.death_zen_losses(death(), &vaults(), limits())
}

fn assert_rejected(error: ListenerError, reason: &str, case: &str) {
    assert_eq!(error.module, "death_zen_vaults.luau", "{case}: {error}");
    assert_eq!(error.event, "on_death_zen_loss", "{case}: {error}");
    assert!(error.message.contains(reason), "{case}: {error}");
}

#[test]
fn a_single_number_keeps_every_vault_default_in_position_order() {
    assert_eq!(
        evaluate(&formula("return 45")).unwrap(),
        losses(45, &[(0, 10), (1, 0), (2, 20)])
    );
}

#[test]
fn the_backpack_only_example_also_runs_with_vaults() {
    let rule = module(include_str!("../examples/death_zen_loss.luau"));
    rule.validate_death_zen_loss(limits()).unwrap();
    assert_eq!(
        evaluate(&rule).unwrap(),
        losses(30, &[(0, 10), (1, 0), (2, 20)])
    );
}

#[test]
fn a_table_charges_only_the_listed_positions() {
    assert_eq!(
        evaluate(&formula("return 0, { [0] = 7, [2] = 9 }")).unwrap(),
        losses(0, &[(0, 7), (1, 0), (2, 9)])
    );
    assert_eq!(
        evaluate(&formula("return 30, {}")).unwrap(),
        losses(30, &[(0, 0), (1, 0), (2, 0)])
    );
}

#[test]
fn the_two_vault_recipe_charges_the_main_vault_and_position_two() {
    let rule = module(include_str!("../examples/death_zen_two_vaults.luau"));
    rule.validate_death_zen_loss(limits()).unwrap();
    assert_eq!(
        evaluate(&rule).unwrap(),
        losses(30, &[(0, 500), (1, 0), (2, 900)])
    );
    assert_eq!(
        rule.death_zen_losses(death(), &[vault(1, 70_000, true, 0)], limits())
            .unwrap(),
        losses(30, &[(1, 0)])
    );
}

#[test]
fn the_selected_vault_recipe_charges_only_the_selection() {
    let rule = module(include_str!("../examples/death_zen_selected_vault.luau"));
    rule.validate_death_zen_loss(limits()).unwrap();
    assert_eq!(
        evaluate(&rule).unwrap(),
        losses(30, &[(0, 0), (1, 0), (2, 900)])
    );
    assert_eq!(
        rule.death_zen_losses(death(), &[vault(0, 50_000, false, 10)], limits())
            .unwrap(),
        losses(30, &[(0, 0)])
    );
}

#[test]
fn a_rule_reads_a_dense_list_ordered_by_position() {
    let rule = formula(
        "assert(death.level == 220 and death.carried_zen == 1000) \
         assert(#death.vaults == 3 and death.vaults[4] == nil) \
         for index, vault in ipairs(death.vaults) do assert(vault.position == index - 1) end \
         local last = death.vaults[3] \
         assert(last.zen == 90000 and last.selected and last.default_loss_zen == 20) \
         assert(not death.vaults[1].selected) \
         return 1",
    );
    assert_eq!(evaluate(&rule).unwrap().carried, 1);
}

#[test]
fn ipairs_visits_every_vault_of_the_account_and_stops() {
    let rule = formula(
        "local seen = 0 \
         for index, vault in ipairs(death.vaults) do \
             assert(vault.position == index - 1) \
             seen += 1 \
         end \
         return seen",
    );
    for extra_count in [0_u16, 1, 4, 20] {
        let all: Vec<_> = (0..=extra_count)
            .map(|position| vault(position, 100, false, 0))
            .collect();
        let result = rule.death_zen_losses(death(), &all, limits()).unwrap();
        assert_eq!(result.carried, u32::from(extra_count) + 1);
        assert_eq!(result.vaults.len(), all.len());
    }
    assert_eq!(
        rule.death_zen_losses(death(), &[], limits())
            .unwrap()
            .carried,
        0
    );
}

#[test]
fn the_recipes_pick_their_vaults_among_all_of_the_account() {
    let all: Vec<_> = (0..=4)
        .map(|position| vault(position, 1_000, position == 4, 0))
        .collect();
    let two = module(include_str!("../examples/death_zen_two_vaults.luau"));
    assert_eq!(
        two.death_zen_losses(death(), &all, limits()).unwrap(),
        losses(30, &[(0, 10), (1, 0), (2, 10), (3, 0), (4, 0)])
    );
    let selected = module(include_str!("../examples/death_zen_selected_vault.luau"));
    assert_eq!(
        selected.death_zen_losses(death(), &all, limits()).unwrap(),
        losses(30, &[(0, 0), (1, 0), (2, 0), (3, 0), (4, 10)])
    );
}

#[test]
fn a_rule_cannot_change_the_vaults_or_read_private_data() {
    for (body, reason) in [
        ("death.vaults = {} return 0", "readonly"),
        ("death.vaults[1] = nil return 0", "readonly"),
        ("death.vaults[4] = death.vaults[1] return 0", "readonly"),
        ("death.vaults[1].zen = 0 return 0", "readonly"),
        ("death.vaults[1].selected = true return 0", "readonly"),
        ("return death.vaults[1].account", "unknown vault.account"),
        ("return death.vaults[1].pin", "unknown vault.pin"),
        ("return death.vaults[1].items", "unknown vault.items"),
    ] {
        assert_rejected(evaluate(&formula(body)).unwrap_err(), reason, body);
    }
}

#[test]
fn invalid_results_produce_no_losses() {
    for (body, reason) in [
        ("return", "optional vault table"),
        ("return 0, {}, 1", "optional vault table"),
        ("return nil", "invalid unsigned integer"),
        ("return '1'", "invalid unsigned integer"),
        ("return -1, {}", "invalid unsigned integer"),
        ("return {}", "invalid unsigned integer"),
        ("return 0, nil", "plain vault losses table"),
        ("return 0, 5", "plain vault losses table"),
        ("return 0, death.vaults[1]", "plain vault losses table"),
        ("return 0, { [3] = 1 }", "unknown vault position 3"),
        ("return 0, { 1, 1, 1 }", "unknown vault position 3"),
        ("return 0, { ['0'] = 1 }", "vault position"),
        ("return 0, { [-1] = 1 }", "vault position"),
        ("return 0, { [0.5] = 1 }", "vault position"),
        ("return 0, { [65536] = 1 }", "vault position"),
        ("return 0, { [true] = 1 }", "vault position"),
        ("return 0, { [0] = -1 }", "death loss for vault 0"),
        ("return 0, { [0] = 1.5 }", "death loss for vault 0"),
        ("return 0, { [0] = '1' }", "death loss for vault 0"),
        ("return 0, { [0] = false }", "death loss for vault 0"),
        ("return 0, { [0] = 0/0 }", "death loss for vault 0"),
        ("return 1001, {}", "exceeds carried_zen"),
        ("return 0, { [0] = 50001 }", "exceeds zen"),
    ] {
        let rule = formula(body);
        rule.validate_death_zen_loss(limits()).unwrap();
        assert_rejected(evaluate(&rule).unwrap_err(), reason, body);
    }
}

#[test]
fn a_large_returned_table_is_rejected() {
    let rule = formula("local all = {} for i = 1, 50000 do all[i] = 0 end return 0, all");
    assert_rejected(
        rule.death_zen_losses(death(), &[vault(0, 1, false, 0)], limits())
            .unwrap_err(),
        "unknown vault position",
        "large table",
    );
}

#[test]
fn each_vault_can_lose_up_to_its_whole_balance() {
    let rich = [vault(u16::MAX, u32::MAX, true, u32::MAX)];
    assert_eq!(
        formula("return death.carried_zen, { [65535] = death.vaults[1].zen }")
            .death_zen_losses(death(), &rich, limits())
            .unwrap(),
        losses(1_000, &[(u16::MAX, u32::MAX)])
    );
}

#[test]
fn a_death_without_authorized_vaults_has_an_empty_list() {
    let rule = formula("assert(#death.vaults == 0) return 5, {}");
    assert_eq!(
        rule.death_zen_losses(death(), &[], limits()).unwrap(),
        losses(5, &[])
    );
    assert_rejected(
        formula("return 0, { [0] = 0 }")
            .death_zen_losses(death(), &[], limits())
            .unwrap_err(),
        "unknown vault position 0",
        "no vaults",
    );
}

#[test]
fn inconsistent_host_facts_are_rejected() {
    let poor = DeathZenLoss {
        carried_zen: 29,
        ..death()
    };
    for (input, lent, reason) in [
        (
            death(),
            vec![vault(2, 5, false, 0), vault(2, 5, false, 0)],
            "duplicate vault position 2",
        ),
        (
            death(),
            vec![vault(0, 5, true, 0), vault(1, 5, true, 0)],
            "more than one selected vault",
        ),
        (
            death(),
            vec![vault(1, 5, false, 6)],
            "default loss for vault 1 exceeds zen",
        ),
        (poor, vec![], "default_loss_zen exceeds carried_zen"),
    ] {
        let error = formula("return 0, {}")
            .death_zen_losses(input, &lent, limits())
            .unwrap_err();
        assert_rejected(error, reason, reason);
    }
}

#[test]
fn the_backpack_entry_point_keeps_its_contract() {
    let one = |body: &str| formula(body).death_zen_loss(death(), limits());
    assert_eq!(one("return 45").unwrap(), 45);
    assert_rejected(
        one("return #death.vaults").unwrap_err(),
        "unknown death.vaults",
        "vaults",
    );
    assert_rejected(
        one("return 0, {}").unwrap_err(),
        "must return one loss",
        "two results",
    );
}

#[test]
fn an_invalid_vault_result_names_the_source_line() {
    let rule = module("\nMUna.on_death_zen_loss(function() return 0, 1 end)");
    assert_rejected(
        evaluate(&rule).unwrap_err(),
        "death_zen_vaults.luau:2",
        "line",
    );
}

#[test]
fn registration_and_budgets_also_apply_with_vaults() {
    assert_rejected(
        evaluate(&module("")).unwrap_err(),
        "missing on_death_zen_loss",
        "registration",
    );
    let expired = Limits {
        deadline: Instant::now(),
        ..limits()
    };
    assert_rejected(
        formula("return 0")
            .death_zen_losses(death(), &vaults(), expired)
            .unwrap_err(),
        "time limit exceeded",
        "expired",
    );
    let short = Limits {
        deadline: Instant::now() + Duration::from_millis(100),
        ..limits()
    };
    assert_rejected(
        formula("while true do end")
            .death_zen_losses(death(), &vaults(), short)
            .unwrap_err(),
        "time limit exceeded",
        "loop",
    );
    let many: Vec<_> = (0..=u16::MAX)
        .map(|position| vault(position, 0, false, 0))
        .collect();
    let small = Limits {
        memory_bytes: NonZeroUsize::new(1024 * 1024).unwrap(),
        ..limits()
    };
    assert_rejected(
        formula("return 0")
            .death_zen_losses(death(), &many, small)
            .unwrap_err(),
        "memory",
        "many vaults",
    );
}

#[test]
fn each_vault_evaluation_starts_without_earlier_state() {
    let rule = module(
        "local calls = 0 \
         MUna.on_death_zen_loss(function(death) \
             calls += 1 \
             assert(death.level ~= 1, 'rechazado') \
             return calls, { [0] = calls } \
         end)",
    );
    let first = losses(1, &[(0, 1), (1, 0), (2, 0)]);
    assert_eq!(evaluate(&rule).unwrap(), first);
    let rejected = DeathZenLoss {
        level: 1,
        ..death()
    };
    assert_rejected(
        rule.death_zen_losses(rejected, &vaults(), limits())
            .unwrap_err(),
        "rechazado",
        "level 1",
    );
    assert_eq!(evaluate(&rule).unwrap(), first);
}

#[test]
fn only_the_vault_profile_declares_vaults() {
    let profile = death_zen_vault_declarations();
    for alias in ["export type DeathVault = {", "export type DeathZenLoss = {"] {
        assert!(profile.contains(alias), "{alias}");
    }
    for field in [
        "read position: number,",
        "read zen: number,",
        "read selected: boolean,",
        "read default_loss_zen: number,",
        "read vaults: { DeathVault },",
    ] {
        assert!(profile.contains(field), "{field}");
    }
    assert_eq!(profile.matches("read on_").count(), 1, "{profile}");
    assert!(!death_zen_loss_declarations().contains("vault"));
}

#[test]
fn only_a_vault_has_a_selected_flag() {
    let rule =
        formula("if death.vaults.selected then return 0, {} end return death.carried_zen, {}");
    assert_rejected(
        evaluate(&rule).unwrap_err(),
        "unknown death.vaults member",
        "selected on list",
    );
    let end = formula("assert(death.vaults[4] == nil) return 0, {}");
    assert_eq!(evaluate(&end).unwrap().carried, 0);
}

#[test]
fn amount_errors_identify_the_balance_without_disclosing_it() {
    for (body, field, amount) in [
        ("return 1001", "exceeds carried_zen", "1000"),
        ("return 0, {[0] = 50001}", "vault 0 exceeds zen", "50000"),
    ] {
        let error = evaluate(&formula(body)).unwrap_err();
        assert!(!error.message.contains(amount), "{error}");
        assert_rejected(error, field, body);
    }
    let invalid = [vault(0, 12345, true, 12346)];
    let error = formula("return 0")
        .death_zen_losses(death(), &invalid, limits())
        .unwrap_err();
    assert!(!error.message.contains("12345"), "{error}");
    assert_rejected(
        error,
        "default loss for vault 0 exceeds zen",
        "invalid host input",
    );
}
