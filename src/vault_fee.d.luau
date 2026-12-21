export type VaultWithdrawalFee = {
    read level: number,
    read has_pin: boolean,
    read kind: "item" | "zen",
    read default_fee_zen: number,
    read max_zen: number,
}
declare MUna: {
    read on_vault_withdrawal_fee: (callback: (withdrawal: VaultWithdrawalFee) -> number) -> (),
}
