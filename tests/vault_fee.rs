use std::{
    num::NonZeroUsize,
    time::{Duration, Instant},
};

use muna::{Limits, Module, VaultWithdrawalFee, VaultWithdrawalKind};

fn limits() -> Limits {
    Limits {
        memory_bytes: NonZeroUsize::new(4 * 1024 * 1024).unwrap(),
        deadline: Instant::now() + Duration::from_secs(5),
    }
}

fn input(kind: VaultWithdrawalKind) -> VaultWithdrawalFee {
    VaultWithdrawalFee {
        level: 40,
        has_pin: true,
        kind,
        default_fee_zen: 140,
        max_zen: 150,
    }
}

fn formula(body: &str) -> Module {
    let text = format!("MUna.on_vault_withdrawal_fee(function(withdrawal) {body} end)");
    Module::compile("vault_fee.luau", &text, limits().deadline).unwrap()
}

#[test]
fn a_rule_can_charge_different_fees_for_items_and_zen() {
    let rule = formula(
        "assert(withdrawal.level == 40 and withdrawal.has_pin) if withdrawal.kind == 'item' then return 0 end return 7",
    );
    rule.validate_vault_withdrawal_fee(limits()).unwrap();
    assert_eq!(
        rule.vault_withdrawal_fee(input(VaultWithdrawalKind::Item), limits())
            .unwrap(),
        0
    );
    assert_eq!(
        rule.vault_withdrawal_fee(input(VaultWithdrawalKind::Zen), limits())
            .unwrap(),
        7
    );
}

#[test]
fn a_rule_cannot_quote_an_invalid_fee_or_change_its_inputs() {
    for body in [
        "return -1",
        "return 1.5",
        "return 151",
        "return '7'",
        "return 0, 1",
        "withdrawal.has_pin = false return 0",
        "return withdrawal.pin",
    ] {
        let error = formula(body)
            .vault_withdrawal_fee(input(VaultWithdrawalKind::Item), limits())
            .unwrap_err();
        assert_eq!(error.event, "on_vault_withdrawal_fee", "{body}: {error}");
    }
}

#[test]
fn invalid_registration_or_expired_evaluation_produces_no_quote() {
    let invalid = "local f = function() return 0 end MUna.on_vault_withdrawal_fee(f) MUna.on_vault_withdrawal_fee(f)";
    let module = Module::compile("vault_fee.luau", invalid, limits().deadline).unwrap();
    assert!(
        module
            .validate_vault_withdrawal_fee(limits())
            .unwrap_err()
            .message
            .contains("duplicate")
    );
    let expired = Limits {
        deadline: Instant::now(),
        ..limits()
    };
    assert!(
        formula("return 7")
            .vault_withdrawal_fee(input(VaultWithdrawalKind::Zen), expired)
            .is_err()
    );
}
