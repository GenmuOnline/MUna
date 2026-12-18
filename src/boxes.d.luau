declare extern type Box with
end

declare extern type LootTable with
end

export type Loot = {
    read tables: LootTables,
    read use_table: (self: Loot, table: LootTable) -> (),
    read multiply_item_chance: (self: Loot, factor: number) -> (),
    read set_chance_percent: (self: Loot, item: ItemDefinition, chance: number) -> (),
    read set_weight: (self: Loot, item: ItemDefinition, weight: number) -> (),
}

export type BoxEvent = {
    read active: boolean,
}

export type BoxContext = {
    read is_vip: boolean,
    read events: BoxEvents,
}

declare MUna: {
    read on_box_open: (callback: (box: Box, loot: Loot, items: Items, context: BoxContext) -> ()) -> (),
}
