mod world;
use muna::{CommandConfig, CommandDecision::*, CommandRegistry, command_declarations};
use std::sync::Arc;
use world::*;

#[test]
fn separate_worlds_resolve_before_authorization() {
    let m = compile(include_str!("../examples/commands.luau"));
    let base =
        CommandRegistry::prepare(&[&m], CLASSES, CommandConfig::default(), limits()).unwrap();
    let other = CommandRegistry::prepare(
        &[&m],
        CLASSES,
        CommandConfig {
            aliases: &[("reset", &["rr"]), ("nivel", &[]), ("post", &["global"])],
            ..Default::default()
        },
        limits(),
    )
    .unwrap();
    for key in ["/rr", "/reset", "/Renacer"] {
        let request = base.resolve(key).unwrap();
        assert_eq!(request.name(), "reset");
        assert_eq!(request.execute(online(&hero()), limits()).unwrap(), Allow);
    }
    let request = other.resolve("/rr   ahora  ").unwrap();
    assert_eq!(request.arguments(), "ahora");
    assert_eq!(
        request.execute(online(&hero()), limits()).unwrap(),
        Deny("Usá /reset sin argumentos.".into())
    );
    assert_eq!(
        base.resolve("/lvl")
            .unwrap()
            .execute(online(&hero()), limits())
            .unwrap(),
        Reply("Tu nivel es 400.".into())
    );
    for key in ["/lvl", "/renacer", "/resetear", "rr", "//rr"] {
        assert!(other.resolve(key).is_none());
    }
    let post = other.resolve("/global Hola  MU").unwrap();
    assert_eq!((post.name(), post.arguments()), ("post", "Hola  MU"));
    assert!(base.resolve("/global").is_none());
    let disabled = CommandRegistry::prepare(
        &[&m],
        CLASSES,
        CommandConfig {
            disabled: &["reset"],
            ..Default::default()
        },
        limits(),
    )
    .unwrap();
    assert!(disabled.resolve("/rr").is_none() && disabled.resolve("/reset").is_none());
}
#[test]
fn locally_staged_revisions_can_replace_the_active_registry() {
    fn stage(alias: &str, revision: &str) -> Result<CommandRegistry, muna::ListenerError> {
        let source = format!(
            "MUna.on_command('info', function(p, c) \
             return c:reply(p.class.key .. ' {revision} ' .. c.arguments) end)"
        );
        let module = compile(&source);
        let class_key = String::from("dark_lord");
        let classes = [class_key.as_str()];
        CommandRegistry::prepare(
            &[&module],
            &classes,
            CommandConfig {
                aliases: &[("info", &[alias])],
                ..Default::default()
            },
            limits(),
        )
    }

    let mut active = Arc::new(stage("old", "first").unwrap());
    let first = Arc::clone(&active);
    let outstanding = first.resolve("/old pending").unwrap();
    assert_eq!(outstanding.name(), "info");

    active = Arc::new(stage("new", "second").unwrap());
    assert!(active.resolve("/old").is_none());
    assert_eq!(
        outstanding.execute(online(&hero()), limits()).unwrap(),
        Reply("dark_lord first pending".into())
    );

    match stage("post", "rejected") {
        Ok(candidate) => active = Arc::new(candidate),
        Err(err) => assert!(err.message.contains("duplicate post"), "{err}"),
    }
    let request = active.resolve("/new current").unwrap();
    assert_eq!(request.name(), "info");
    assert_eq!(
        request.execute(online(&hero()), limits()).unwrap(),
        Reply("dark_lord second current".into())
    );
}

#[test]
fn validates_effective_names_across_modules() {
    let m = compile(include_str!("../examples/commands.luau"));
    let other = compile("MUna.on_command('RR',function()end)");
    for modules in [[&m, &other], [&other, &m], [&m, &m]] {
        assert!(CommandRegistry::prepare(&modules, CLASSES, Default::default(), limits()).is_err());
    }
    for aliases in [
        vec![""],
        vec!["a b"],
        vec!["/rr"],
        vec!["lvl"],
        vec!["shutdown"],
        vec!["post"],
        vec!["a", "A"],
    ] {
        assert!(
            CommandRegistry::prepare(
                &[&m],
                CLASSES,
                CommandConfig {
                    aliases: &[("reset", &aliases)],
                    reserved: &["shutdown"],
                    ..Default::default()
                },
                limits()
            )
            .is_err()
        );
    }
    for src in [
        "",
        "MUna.on_command('post',function()end)",
        "MUna.on_command('ok',1)",
        "MUna.on_command('a',{x={}},function()end)",
        "MUna.on_command('ok',{aliases={[2]='a'}},function()end)",
        "MUna.on_command('ok',{aliases={1}},function()end)",
        "MUna.on_command('ok',{aliases={'a', 'A'}},function()end)",
        "MUna.on_command('ok',function()end) return nil",
    ] {
        assert!(
            CommandRegistry::prepare(&[&compile(src)], CLASSES, Default::default(), limits())
                .is_err(),
            "{src}"
        );
    }
}
#[test]
fn decisions_are_scoped_single_and_typed() {
    let m = compile(
        r#"
        local calls=0
        MUna.on_command("info",function(p,c)
            calls+=1
            assert(calls==1 and p.class==classes.dark_lord and p.class.key=="dark_lord")
            assert(p.name=="Aster" and p.world==3 and p.stats.command==30 and p.stats.strength==123)
            assert(p.resets==10 and p.unspent_points==120 and p.vip==1 and p.zen==8000000)
            assert(not MUna.on_reset and not MUna.on_starter and not require and not ffi)
            return c:reply(c.arguments)
        end)
    "#,
    );
    let registry = CommandRegistry::prepare(&[&m], CLASSES, Default::default(), limits()).unwrap();
    for _ in 0..2 {
        assert_eq!(
            registry
                .resolve("/info Hola")
                .unwrap()
                .execute(online(&hero()), limits())
                .unwrap(),
            Reply("Hola".into())
        );
    }
    for body in [
        "",
        "return true",
        "return {}",
        "return c:reply('')",
        "return c:reply(1)",
        "return c:reply('a'),nil",
        "return c:allow()",
        "return c.reply({},'a')",
        "c:reply('a') return c:reply('b')",
        "c:reply('a') error('late')",
        "p.level=5 return c:reply('ok')",
        "p.stats.strength=1 return c:reply('ok')",
        "local a=p.levl return c:reply('ok')",
        "classes.dark_lord.key='x' return c:reply('ok')",
        "c.arguments='changed' return c:reply('ok')",
        "MUna.on_command('other',function()end) return c:reply('ok')",
    ] {
        let src = format!("MUna.on_command('q',function(p,c) {body} end)");
        let module = compile(&src);
        let reg =
            CommandRegistry::prepare(&[&module], CLASSES, Default::default(), limits()).unwrap();
        assert!(
            reg.resolve("/q")
                .unwrap()
                .execute(online(&hero()), limits())
                .is_err(),
            "{src}"
        );
    }
    let types = command_declarations(CLASSES);
    for field in [
        "on_command",
        "aliases",
        "PlayerCommand",
        "Player",
        "Stats",
        "dark_lord",
        "arguments",
        "reply",
    ] {
        assert!(types.contains(field), "{field}");
    }
    assert!(!types.contains("on_reset") && !types.contains("on_starter"));
}

#[test]
fn native_routes_and_empty_worlds_honor_deadlines() {
    let registry = CommandRegistry::prepare(&[], CLASSES, Default::default(), limits()).unwrap();
    let mut expired = limits();
    expired.deadline = std::time::Instant::now();
    assert!(CommandRegistry::prepare(&[], CLASSES, Default::default(), expired).is_err());
    let err = registry
        .resolve("/post text")
        .unwrap()
        .execute(online(&hero()), expired)
        .unwrap_err();
    assert_eq!(err.module, "world");
    assert_eq!(err.event, "execute command");
    assert!(
        err.message.contains("execution time limit exceeded"),
        "{err}"
    );
}

#[test]
fn expired_scripted_requests_report_the_module_and_execution_phase() {
    let module = compile(include_str!("../examples/commands.luau"));
    let registry =
        CommandRegistry::prepare(&[&module], CLASSES, Default::default(), limits()).unwrap();
    let mut expired = limits();
    expired.deadline = std::time::Instant::now();
    let err = registry
        .resolve("/lvl")
        .unwrap()
        .execute(online(&hero()), expired)
        .unwrap_err();
    assert_eq!(err.module, "test.luau");
    assert_eq!(err.event, "execute command");
    assert!(
        err.message.contains("execution time limit exceeded"),
        "{err}"
    );
}

#[test]
fn checks_the_byte_budget_while_decoding_and_shares_the_canonical_name() {
    let m = compile(
        r#"
        local a = "x"
        for n=1,15 do a=a..a end
        local aliases = {}
        for n=1,129 do aliases[n]=a end
        aliases[130] = false
        MUna.on_command("example", {aliases=aliases}, function() end)
    "#,
    );
    let mut l = limits();
    l.memory_bytes = (4 << 20).try_into().unwrap();
    let Err(err) = CommandRegistry::prepare(&[&m], CLASSES, Default::default(), l) else {
        panic!()
    };
    assert!(err.message.contains("name budget"), "{err}");
    let m = compile(include_str!("../examples/commands.luau"));
    let reg = CommandRegistry::prepare(&[&m], CLASSES, Default::default(), limits()).unwrap();
    assert!(std::ptr::eq(
        reg.resolve("/rr").unwrap().name(),
        reg.resolve("/reset").unwrap().name()
    ));
}

#[test]
fn disabled_names_must_identify_an_existing_command() {
    for wrong in ["resett", "rr"] {
        let module = compile(include_str!("../examples/commands.luau"));
        assert!(
            CommandRegistry::prepare(
                &[&module],
                CLASSES,
                CommandConfig {
                    disabled: &[wrong],
                    ..Default::default()
                },
                limits()
            )
            .is_err()
        );
    }
}
