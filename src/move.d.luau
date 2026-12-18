export type MovePlayer = Player & {
    read gm_active: boolean,
    read has_permission: (self: MovePlayer, permission: string) -> boolean,
}
export type MoveDestination = { read map: string, read x: number, read y: number }
type MoveDecision = { read __opaque: never }
export type MoveCommand = {
    read arguments: string,
    read target: string?,
    read destination: MoveDestination,
    read allow: (self: MoveCommand) -> MoveDecision,
    -- Only available for self-travel (target is nil).
    read allow_with_zen_cost: (self: MoveCommand, zen: number) -> MoveDecision,
    read deny: (self: MoveCommand, reason: string) -> MoveDecision,
    read reply: (self: MoveCommand, text: string) -> MoveDecision,
}
type MoveHandler = (player: MovePlayer, command: MoveCommand) -> MoveDecision
type MoveCommandOptions = { aliases: {string} }
declare MUna: {
    read on_command: ((name: "move", callback: MoveHandler) -> ())
        & ((name: "move", options: MoveCommandOptions, callback: MoveHandler) -> ()),
}
