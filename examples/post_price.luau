--!strict
MUna.on_post_price(function(post: PostPriceContext): number
    local price = 10000 + 2000 * post.recent_posts
    if post.sender.level >= 200 then
        price -= 5000
    end
    if price > post.max_zen then
        return post.max_zen
    end
    return price
end)
