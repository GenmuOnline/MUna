export type CharacterClass = { read key: string }
export type StatLevelUp = {
    read class: CharacterClass,
    read level: number,
    read default_points: number,
}
