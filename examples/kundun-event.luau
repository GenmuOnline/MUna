--!strict
MUna.on_box_open(function(_box: Box, loot: Loot, _, context: BoxContext)
    if context.events.festival.active then
        loot:use_table(loot.tables.festival)
    end
    if context.is_vip then
        loot:multiply_item_chance(1.5)
    end
end)
