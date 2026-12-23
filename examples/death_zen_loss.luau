--!strict
-- Conserva la pérdida que calcula el servidor. Se puede devolver cualquier
-- entero desde 0 hasta death.carried_zen, el Zen que lleva el personaje.
MUna.on_death_zen_loss(function(death: DeathZenLoss): number
    return death.default_loss_zen
end)
