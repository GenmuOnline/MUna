--!strict
-- Además de la mochila, cobra el 1 % del baúl principal (0) y el 1 % del
-- baúl de la posición 2. Un baúl que el servidor no preste no se cobra.
MUna.on_death_zen_loss(function(death: DeathZenLoss): (number, { [number]: number })
    local losses: { [number]: number } = {}
    for _, vault in ipairs(death.vaults) do
        if vault.position == 0 or vault.position == 2 then
            losses[vault.position] = vault.zen // 100
        end
    end
    return death.default_loss_zen, losses
end)
