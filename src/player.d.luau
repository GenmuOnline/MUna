export type CharacterClass = { read key: string }
export type Stats = {
    read strength: number,
    read agility: number,
    read vitality: number,
    read energy: number,
    read command: number?,
}
export type Character = {
    read name: string,
    read class: CharacterClass,
    read level: number,
    read zen: number,
    read resets: number,
    read vip: number,
    read unspent_points: number,
    read stats: Stats,
}
export type Player = Character & { read world: number }
