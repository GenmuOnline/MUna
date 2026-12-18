export type ChatChannel = { read __channel: never }
export type ChatColor = { read __color: never }
export type ChatSender = {
    read name: string,
    read world: number,
    read gm_active: boolean,
}
export type ChatMessage = {
    read sender: ChatSender,
    read set_color: (self: ChatMessage, color: ChatColor) -> (),
    read show_world: (self: ChatMessage) -> (),
    read show_gm_badge: (self: ChatMessage) -> (),
}
export type ChatHandler = (message: ChatMessage) -> ()
declare MUna: {
    read on_chat: (channel: ChatChannel, callback: ChatHandler) -> (),
}
