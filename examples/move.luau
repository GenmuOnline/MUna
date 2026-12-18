--!strict
local minimum_travel_level = 50
local magic_gladiator_level = 32
local travel_zen_cost = 2000

MUna.on_command("move", function(player: MovePlayer, command: MoveCommand)
    if command.target ~= nil then
        if player.gm_active and player:has_permission("player.move") then
            return command:allow()
        end
        return command:deny("Activá el modo GM y verificá el permiso de traslado.")
    end

    local map = command.destination.map
    if map ~= "lorencia" and map ~= "noria" then
        return command:deny("Este mapa no admite viajes.")
    end
    local level = minimum_travel_level
    if player.class.key == "magic_gladiator" then
        level = magic_gladiator_level
    end
    if player.level < level then
        return command:deny("Necesitás nivel " .. level .. " para viajar.")
    end
    if player.zen < travel_zen_cost then
        return command:deny("Necesitás " .. travel_zen_cost .. " Zen para viajar.")
    end
    return command:allow_with_zen_cost(travel_zen_cost)
end)
