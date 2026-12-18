--!strict
MUna.on_win(function(winner, rewards)
    local group: RewardGroup = rewards.ancient
    winner:give_random(group)
end)
