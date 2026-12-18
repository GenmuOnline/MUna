--!strict
local function on_reset(player: Player, reset: Reset): ()
    if player.level < 400 then
        return reset:deny("Necesitás nivel 400.")
    end
    if player.resets >= 100 then
        return reset:deny("Alcanzaste el máximo de resets.")
    end

    local points = 300 * (player.resets + 1)
    reset:set_cost(5_000_000)
    reset:set_level(1)
    reset:restore_base_stats()
    reset:set_points(points)
end

MUna.on_reset(on_reset)
