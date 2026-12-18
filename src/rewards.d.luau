declare extern type RewardGroup with
end

export type RewardSettings = {
    level: number?,
    excellent_count: number?,
}

export type Winner = {
    read give: (self: Winner, item: ItemDefinition, settings: RewardSettings?) -> (),
    read give_random: (self: Winner, group: RewardGroup, settings: RewardSettings?) -> (),
}
