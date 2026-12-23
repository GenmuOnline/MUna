export type CharacterClass = { read key: string }
export type ExperienceContributor = {
    read recipient: number,
    read level: number,
    read class: CharacterClass,
    read damage: number,
}
export type ExperienceMember = {
    read recipient: number,
    read level: number,
    read class: CharacterClass,
}
export type MonsterExperience = {
    read mode: "individual" | "party",
    read monster_level: number,
    read monster_max_life: number,
    read finisher_level: number,
    read contributions: { ExperienceContributor },
    read party_members: { ExperienceMember },
    read roll_for: (self: MonsterExperience, recipient: number) -> number,
    read party_roll: (self: MonsterExperience) -> number,
}
export type ExperienceShare = {
    recipient: number,
    base_experience: number,
}
export type MonsterExperienceProposal = {
    shares: { ExperienceShare },
    party_total: number?,
}
