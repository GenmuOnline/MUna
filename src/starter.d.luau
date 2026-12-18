type CharacterClass = {
    read key: string,
}

type ItemDefinition = {
    read key: string,
    read durability: number,
    read required_strength: (self: ItemDefinition, level: number) -> number,
}

type StarterOptions = {
    skill: number?,
    luck: number?,
    additional: number?,
    excellent: number?,
    wing_special: number?,
}

type StarterSettings = {
    level: number?,
    durability: number?,
    options: StarterOptions?,
    count: number?,
    slot: number?,
}

type StarterKit = {
    read class: CharacterClass,
    read add: (self: StarterKit, item: ItemDefinition, settings: StarterSettings?) -> (),
}
