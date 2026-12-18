mod world;
use muna::{CommandConfig, CommandDecision::*, CommandRegistry, command_declarations};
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
        "p.level=5",
        "p.stats.strength=1",
        "local a=p.levl",
        "classes.dark_lord.key='x'",
        "c.arguments='changed'",
        "MUna.on_command('other',function()end)",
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
