--!strict
local _ = Chat.Channel.Whisper.__channel
local _ = Chat.Color.Cyan.__color
MUna.on_chat(Chat.Color.Cyan, function() end)
MUna.on_chat(Chat.Channel.Whisper, function(message)
    message:set_color(Chat.Channel.Whisper)
end)
