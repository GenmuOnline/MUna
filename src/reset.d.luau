export type Reset = {
    read set_level: (self: Reset, level: number) -> (),
    read restore_base_stats: (self: Reset) -> (),
    read add_points: (self: Reset, amount: number) -> (),
    read set_points: (self: Reset, total: number) -> (),
    read set_cost: (self: Reset, zen: number) -> (),
    read move_to_town: (self: Reset) -> (),
    read deny: (self: Reset, reason: string) -> (),
}
declare MUna: {
    read on_reset: (callback: (player: Player, reset: Reset) -> ()) -> (),
}
