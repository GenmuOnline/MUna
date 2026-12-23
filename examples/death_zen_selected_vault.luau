--!strict
-- Además de la mochila, cobra el 1 % del baúl seleccionado. Los demás, y
-- todos cuando no hay selección, pierden cero.
MUna.on_death_zen_loss(function(death: DeathZenLoss): (number, { [number]: number })
    local losses: { [number]: number } = {}
    for _, vault in ipairs(death.vaults) do
        if vault.selected then
            losses[vault.position] = vault.zen // 100
        end
    end
    return death.default_loss_zen, losses
end)
