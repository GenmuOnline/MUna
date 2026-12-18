type CommandDecision = { read __opaque: never }
type PlayerCommand = {
    read arguments: string,
    read allow: (self: PlayerCommand) -> CommandDecision,
    read deny: (self: PlayerCommand, reason: string) -> CommandDecision,
    read reply: (self: PlayerCommand, text: string) -> CommandDecision,
}
type CommandHandler = (player: Player, command: PlayerCommand) -> CommandDecision
type CommandOptions = { aliases: {string} }
declare MUna: {
    read on_command: ((name: string, callback: CommandHandler) -> ())
        & ((name: string, options: CommandOptions, callback: CommandHandler) -> ()),
}
