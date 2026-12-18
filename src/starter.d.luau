export type CharacterClass = {
    read key: string,
}

export type ItemDefinition = {
    read key: string,
    read durability: number,
    read required_strength: (self: ItemDefinition, level: number) -> number,
}

export type StarterOptions = {
    skill: number?,
    luck: number?,
    additional: number?,
    excellent: number?,
    wing_special: number?,
}

export type StarterSettings = {
    level: number?,
    durability: number?,
    options: StarterOptions?,
    count: number?,
    slot: number?,
}

export type StarterKit = {
    read class: CharacterClass,
    read add: (self: StarterKit, item: ItemDefinition, settings: StarterSettings?) -> (),
}
