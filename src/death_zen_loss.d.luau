export type DeathZenLoss = {
    read level: number,
    read reputation: number,
    read map_number: number,
    read carried_zen: number,
    read default_loss_zen: number,
}
declare MUna: {
    read on_death_zen_loss: (callback: (death: DeathZenLoss) -> number) -> (),
}
