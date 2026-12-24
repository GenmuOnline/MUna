--!strict
-- Valores de ensayo que distinguen la clase. No es la fórmula de un mundo real.
MUna.on_monster_experience(function(kill, classes)
    local shares = {}
    if kill.mode == "individual" then
        for index, contribution in ipairs(kill.contributions) do
            shares[index] = { recipient = contribution.recipient, base_experience = 24 }
        end
        return { shares = shares }
    end

    for index, member in ipairs(kill.party_members) do
        local experience = if member.class == classes.fairy_elf then 16 else 14
        shares[index] = { recipient = member.recipient, base_experience = experience }
    end
    return { shares = shares, party_total = if #shares == 0 then 0 else 24 }
end)
