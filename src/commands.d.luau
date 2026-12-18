export type CommandDecision = { read __opaque: never }
export type PlayerCommand = {
    read arguments: string,
    read allow: (self: PlayerCommand) -> CommandDecision,
    read deny: (self: PlayerCommand, reason: string) -> CommandDecision,
    read reply: (self: PlayerCommand, text: string) -> CommandDecision,
}
export type CommandHandler = (player: Player, command: PlayerCommand) -> CommandDecision
export type CommandOptions = { aliases: {string} }
declare MUna: {
    read on_command: ((name: string, callback: CommandHandler) -> ())
        & ((name: string, options: CommandOptions, callback: CommandHandler) -> ()),
}
