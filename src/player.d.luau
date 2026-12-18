type CharacterClass = { read key: string }
type Stats = {
    read strength: number,
    read agility: number,
    read vitality: number,
    read energy: number,
    read command: number?,
}
type Character = {
    read name: string,
    read class: CharacterClass,
    read level: number,
    read zen: number,
    read resets: number,
    read vip: number,
    read unspent_points: number,
    read stats: Stats,
}
type Player = Character & { read world: number }
