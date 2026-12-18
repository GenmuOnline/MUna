--!strict
MUna.on_reset(function(player, reset)
    if player.level < 400 then
        return reset:deny("Necesitás nivel 400.")
    end
    reset:set_level(1)
    reset:add_points(300 + player.resets * 10)
end)
