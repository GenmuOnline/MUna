--!strict
MUna.on_chat(Chat.Channel.Whisper, function(message: ChatMessage)
    message:set_color(Chat.Color.Cyan)
    message:show_world()
    if message.sender.gm_active then
        message:show_gm_badge()
    end
end)
