--!strict
MUna.on_win(function(winner, rewards)
    winner:give_random(rewards.weapons, {
        level = 7,
        excellent_count = 3,
    })
end)
