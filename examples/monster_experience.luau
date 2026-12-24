--!strict
-- Valores de ensayo del Bull Fighter. No es la fórmula de un mundo real.
MUna.on_monster_experience(function(kill)
    local shares = {}
    if kill.mode == "individual" then
        for index, contribution in ipairs(kill.contributions) do
            shares[index] = { recipient = contribution.recipient, base_experience = 24 }
        end
        return { shares = shares }
    end

    for index, member in ipairs(kill.party_members) do
        shares[index] = { recipient = member.recipient, base_experience = 14 }
    end
    return { shares = shares, party_total = if #shares == 0 then 0 else 24 }
end)
