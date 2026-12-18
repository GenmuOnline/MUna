use muna::{
    Error, Module, StarterArgs,
    mlua::{Lua, Result as LuaResult, Scope},
};
use std::{
    num::NonZeroUsize,
    time::{Duration, Instant},
};

pub fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

pub fn memory() -> NonZeroUsize {
    NonZeroUsize::new(4 * 1024 * 1024).unwrap()
}

pub fn empty(lua: &Lua, _: &Scope<'_, '_>) -> LuaResult<StarterArgs> {
    Ok(StarterArgs {
        kit: lua.create_table()?,
        items: lua.create_table()?,
        classes: lua.create_table()?,
    })
}

pub fn run(source: &str) -> Result<(), Error> {
    let end = deadline();
    Module::compile("welcome.luau", source, end)?.run(memory(), end, empty)
}
