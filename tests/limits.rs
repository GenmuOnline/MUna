mod support;
use muna::{Module, Phase};
use std::{
    num::NonZeroUsize,
    time::{Duration, Instant},
};
use support::{deadline, empty, memory, run};

#[test]
fn isolates_module_code() {
    run(r#"
    assert(not require and not loadstring and not _G and not getfenv and not setfenv)
    assert(not pcall and not xpcall and not coroutine and not io and not os and not math)
    assert(not debug and not ffi and not package and not load and not getmetatable)
    assert(not rawset and not rawget and not string and not print and not table and not task)
    MUna.on_starter(function()
        assert(not require and not debug and not math)
        local sum=0
        for _,n in ipairs({1,2}) do sum+=n end
        assert(sum==3)
    end)
    "#)
    .unwrap();
}
#[test]
fn the_contract_and_host_views_are_read_only() {
    for stmt in [
        "MUna.on_starter=nil",
        "MUna.x=0",
        "kit.class=1",
        "items.kris=1",
        "classes.dark_lord=1",
        "new_global=2",
    ] {
        let source = format!("MUna.on_starter(function(kit,items,classes) {stmt} end)");
        assert!(run(&source).is_err(), "{stmt}");
    }
}

#[test]
fn expired_budget_rejects_compilation_and_execution() {
    let src = "MUna.on_starter(function() end)";
    assert!(Module::compile("old", src, Instant::now()).is_err());
    let m = Module::compile("old", src, deadline()).unwrap();
    assert!(m.run(memory(), Instant::now(), empty).is_err());
    assert!(m.run(NonZeroUsize::MIN, deadline(), empty).is_err());
}

#[test]
fn stops_expensive_modules() {
    for (code, reason) in [
        ("while true do end", "time limit exceeded"),
        ("local x={} for i=1,1000000 do x[i]={i} end", "memory"),
    ] {
        for (src, phase) in [
            (code.to_owned(), Phase::Load),
            (
                format!("MUna.on_starter(function() {code} end)"),
                Phase::Starter,
            ),
        ] {
            let m = Module::compile("costly.luau", &src, deadline()).unwrap();
            let end = if reason == "time limit exceeded" {
                Instant::now() + Duration::from_millis(150)
            } else {
                deadline()
            };
            let err = m
                .run(NonZeroUsize::new(512 * 1024).unwrap(), end, empty)
                .unwrap_err();
            assert_eq!(err.module, "costly.luau");
            assert_eq!(err.phase, phase);
            assert!(err.message.to_lowercase().contains(reason), "{err}");
        }
    }
    run("MUna.on_starter(function()end)").unwrap();
}

#[test]
fn rejects_a_late_native_result() {
    let module = Module::compile(
        "slow.luau",
        "MUna.on_starter(function(kit) kit:add() end)",
        deadline(),
    )
    .unwrap();
    let end = Instant::now() + Duration::from_millis(100);
    let result = module.run(memory(), end, |lua, scope| {
        let args = empty(lua, scope)?;
        args.kit.set(
            "add",
            scope.create_function(move |_, ()| {
                std::thread::sleep(end.saturating_duration_since(Instant::now()));
                Ok(())
            })?,
        )?;
        Ok(args)
    });
    let error = result.unwrap_err();
    assert_eq!(error.phase, muna::Phase::Starter);
    assert!(error.message.contains("time limit"));
}

#[test]
fn a_late_native_error_keeps_its_location_and_reason() {
    let module = Module::compile(
        "kits.luau",
        "MUna.on_starter(function(kit)\nkit:add()\nend)",
        deadline(),
    )
    .unwrap();
    let end = Instant::now() + Duration::from_millis(100);
    let error = module
        .run(memory(), end, |lua, scope| {
            let args = empty(lua, scope)?;
            args.kit.set(
                "add",
                scope.create_function(move |_, ()| -> muna::mlua::Result<()> {
                    std::thread::sleep(end.saturating_duration_since(Instant::now()));
                    Err(muna::mlua::Error::runtime("invalid level"))
                })?,
            )?;
            Ok(args)
        })
        .unwrap_err();
    assert_eq!(error.phase, muna::Phase::Starter);
    for fragment in ["time limit exceeded", "kits.luau:2", "invalid level"] {
        assert!(error.message.contains(fragment), "{error}");
    }
}
