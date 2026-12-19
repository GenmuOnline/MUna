export type ItemDefinition = {
    read key: string,
    read durability: number,
    read required_strength: (self: ItemDefinition, level: number) -> number,
}
