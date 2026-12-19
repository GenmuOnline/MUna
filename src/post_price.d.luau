export type PostPriceSender = { read level: number }
export type PostPriceContext = {
    read sender: PostPriceSender,
    read recent_posts: number,
    read window_seconds: number,
    read max_zen: number,
}
declare MUna: {
    read on_post_price: (callback: (post: PostPriceContext) -> number) -> (),
}
