--!strict
MUna.on_vault_withdrawal_fee(function(withdrawal: VaultWithdrawalFee): number
    if withdrawal.kind == "item" then
        return 0
    end
    return withdrawal.default_fee_zen
end)
