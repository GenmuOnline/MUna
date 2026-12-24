--!strict
-- Valores de ensayo. No es la regla de un mundo real.
MUna.on_stat_points(function(level_up, classes)
    if level_up.class == classes.dark_lord and level_up.level >= 221 then
        return level_up.default_points + 1
    end
    return level_up.default_points
end)
