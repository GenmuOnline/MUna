--!strict
local function handle_reset(player: Player, command: PlayerCommand)
    if command.arguments ~= "" then
        return command:deny("Usá /reset sin argumentos.")
    end
    return command:allow()
end

MUna.on_command("reset", { aliases = { "rr", "renacer" } }, handle_reset)

MUna.on_command("nivel", { aliases = { "lvl" } }, function(player, command)
    return command:reply("Tu nivel es " .. player.level .. ".")
end)
