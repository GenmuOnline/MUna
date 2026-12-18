//! An isolated calculation over a host-provided publication snapshot.

use mlua::{Error, Function, Lua, MultiValue, Result, Value};

use crate::{
    Limits, ListenerError, Module,
    values::{number, seal},
};

const EVENT: &str = "on_post_price";

/// The inputs for one `/post` quote. The host validates configuration and
/// computes the recent count before evaluation.
#[derive(Clone, Copy, Debug)]
pub struct PostPriceContext {
    /// The requesting character's current level.
    pub sender_level: u16,
    /// Accepted posts by this character in this world during the preceding window.
    pub recent_posts: u32,
    /// The duration of that window in seconds.
    pub window_seconds: u32,
    /// Maximum permitted charge in Zen, within the generation's range.
    pub max_zen: u32,
}

/// Editor declarations for a module that computes the price of a post.
pub fn post_price_declarations() -> &'static str {
    include_str!("post_price.d.luau")
}

impl Module {
    /// Check a candidate's registration within the host's limits.
    ///
    /// To check the formula itself, call [Self::post_price] with representative
    /// inputs before publishing the revision.
    pub fn validate_post_price(&self, limits: Limits) -> std::result::Result<(), ListenerError> {
        self.evaluate_profile(EVENT, limits, |lua| self.load_post_price(lua).map(drop))
    }

    /// Compute one price in Zen, including an explicit zero, in a fresh VM.
    ///
    /// A failed evaluation supplies no price. The host owns authorization,
    /// the recent-post window, publication, and charging.
    pub fn post_price(
        &self,
        input: PostPriceContext,
        limits: Limits,
    ) -> std::result::Result<u32, ListenerError> {
        self.evaluate_profile(EVENT, limits, |lua| {
            let listener = self.load_post_price(lua)?;
            let sender = lua.create_table()?;
            sender.set("level", input.sender_level)?;
            seal(lua, &sender, "post.sender")?;

            let post = lua.create_table()?;
            post.set("sender", sender)?;
            post.set("recent_posts", input.recent_posts)?;
            post.set("window_seconds", input.window_seconds)?;
            post.set("max_zen", input.max_zen)?;
            seal(lua, &post, "post")?;

            limits.check()?;
            let returned = listener.call(post)?;
            price_in_zen(returned, input.max_zen).map_err(|error| {
                if let Some(line) = listener.info().line_defined {
                    Error::runtime(format!("{}:{line}: {error}", self.name))
                } else {
                    error
                }
            })
        })
    }

    fn load_post_price(&self, lua: &Lua) -> Result<Function> {
        let mut listener = None;
        self.load_profile(lua, EVENT, None, |mut args| {
            let [Value::Function(function)] = args.make_contiguous() else {
                return Err(Error::runtime("on_post_price expects exactly one function"));
            };
            if listener.is_some() {
                return Err(Error::runtime("duplicate on_post_price"));
            }
            listener = Some(function.clone());
            Ok(())
        })?;
        listener.ok_or_else(|| Error::runtime("missing on_post_price"))
    }
}

fn price_in_zen(mut returned: MultiValue, max_zen: u32) -> Result<u32> {
    let [zen] = returned.make_contiguous() else {
        return Err(Error::runtime(
            "on_post_price must return exactly one price in Zen",
        ));
    };
    let zen = number(zen, "post price in Zen")?;
    if zen > max_zen {
        return Err(Error::runtime(format!(
            "post price in Zen exceeds post.max_zen ({max_zen})"
        )));
    }
    Ok(zen)
}
