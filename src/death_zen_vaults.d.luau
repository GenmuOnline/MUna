export type DeathVault = {
    read position: number,
    read zen: number,
    read selected: boolean,
    read default_loss_zen: number,
}
export type DeathZenLoss = {
    read level: number,
    read reputation: number,
    read map_number: number,
    read carried_zen: number,
    read default_loss_zen: number,
    read vaults: { DeathVault },
}
declare MUna: {
    -- A second result, when present, is the table of losses by vault position.
    read on_death_zen_loss: (callback: (death: DeathZenLoss) -> (number, ...{ [number]: number })) -> (),
}
