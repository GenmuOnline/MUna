mod world;
use muna::{
    CommandConfig, CommandDecision::*, CommandRegistry, GmContext, MOVE_PERMISSION, MoveContext,
    MoveDecision, MoveDestination, Player, command_declarations,
};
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

#[test]
fn native_move_filters_use_the_policy_of_each_world() {
    let example = include_str!("../examples/move.luau");
    let first = compile(example);
    let second =
        compile(&example.replace("minimum_travel_level = 50", "minimum_travel_level = 55"));
    let prepare = |module: &muna::Module| {
        CommandRegistry::prepare_with_move(
            &[module],
            &["dark_lord", "magic_gladiator"],
            CommandConfig {
                aliases: &[("move", &["viajar"])],
                ..Default::default()
            },
            limits(),
        )
        .unwrap()
    };
    let first = prepare(&first);
    let second = prepare(&second);
    for (registry, world, class, level, expected) in [
        (
            &first,
            3,
            "dark_lord",
            49,
            MoveDecision::Deny("Necesitás nivel 50 para viajar.".into()),
        ),
        (
            &first,
            3,
            "dark_lord",
            50,
            MoveDecision::Allow { zen: 2000 },
        ),
        (
            &second,
            4,
            "dark_lord",
            50,
            MoveDecision::Deny("Necesitás nivel 55 para viajar.".into()),
        ),
        (
            &first,
            3,
            "magic_gladiator",
            31,
            MoveDecision::Deny("Necesitás nivel 32 para viajar.".into()),
        ),
        (
            &first,
            3,
            "magic_gladiator",
            32,
            MoveDecision::Allow { zen: 2000 },
        ),
    ] {
        let mut actor = hero();
        actor.class = class.into();
        actor.level = level;
        let request = registry.resolve("/VIAJAR Lorencia").unwrap();
        assert_eq!(request.name(), "move");
        assert!(request.has_filter());
        let decision = request
            .execute_move(
                Player {
                    character: &actor,
                    world,
                },
                GmContext {
                    gm_active: false,
                    permissions: &[(MOVE_PERMISSION, false)],
                },
                MOVE,
                limits(),
            )
            .unwrap();
        assert_eq!(decision, expected);
        assert_eq!(actor.zen, 8_000_000);
    }
}

#[test]
fn administrative_move_requires_gm_and_a_current_world_grant_before_luau() {
    let allow = compile("MUna.on_command('move',function(p,c) return c:allow() end)");
    let registry =
        CommandRegistry::prepare_with_move(&[&allow], CLASSES, Default::default(), limits())
            .unwrap();
    let staff = MoveContext {
        target: Some("Ana"),
        ..MOVE
    };
    for (gm_active, permissions) in [
        (false, &[(MOVE_PERMISSION, true)][..]),
        (true, &[(MOVE_PERMISSION, false)][..]),
        (true, &[][..]),
    ] {
        let err = registry
            .resolve("/move Ana Lorencia 125 130")
            .unwrap()
            .execute_move(
                online(&hero()),
                GmContext {
                    gm_active,
                    permissions,
                },
                staff,
                limits(),
            )
            .unwrap_err();
        assert_eq!(err.event, "execute command");
        assert!(
            err.message
                .contains("administrative move requires GM mode and player.move"),
            "{err}"
        );
    }
    let decision = registry
        .resolve("/move Ana Lorencia 125 130")
        .unwrap()
        .execute_move(
            online(&hero()),
            GmContext {
                gm_active: true,
                permissions: &[(MOVE_PERMISSION, true)],
            },
            staff,
            limits(),
        )
        .unwrap();
    assert_eq!(decision, MoveDecision::Allow { zen: 0 });
}

const MOVE: MoveContext<'_> = MoveContext {
    target: None,
    destination: MoveDestination {
        map: "lorencia",
        x: 125,
        y: 130,
    },
};

#[test]
fn move_filter_has_strict_read_only_inputs() {
    let prepared = |body: &str| {
        let source = format!("MUna.on_command('move',function(p,c) {body} end)");
        let module = compile(&source);
        CommandRegistry::prepare_with_move(&[&module], CLASSES, Default::default(), limits())
            .unwrap()
    };
    let permissions = [(MOVE_PERMISSION, false), ("player.inspect", true)];
    let run = |registry: &CommandRegistry| {
        registry.resolve("/move Lorencia  ").unwrap().execute_move(
            online(&hero()),
            GmContext {
                gm_active: false,
                permissions: &permissions,
            },
            MOVE,
            limits(),
        )
    };

    let valid = prepared(
        r#"
        assert(c.arguments == "Lorencia")
        assert(c.target == nil and c.destination.map == "lorencia")
        assert(c.destination.x == 125 and c.destination.y == 130)
        assert(p.gm_active == false and p:has_permission("player.move") == false)
        assert(p:has_permission("player.inspect") == true)
        return c:allow()
        "#,
    );
    assert_eq!(run(&valid).unwrap(), MoveDecision::Allow { zen: 0 });
    for (expression, message) in [
        (
            "p:has_permission('player.mov')",
            "unknown permission \"player.mov\"",
        ),
        ("p:has_permission()", "expected exactly one permission"),
        (
            "p:has_permission('player.move', nil)",
            "expected exactly one permission",
        ),
        (
            "p:has_permission(42)",
            "permission must be nonempty UTF-8 text",
        ),
        (
            "p:has_permission('')",
            "permission must be nonempty UTF-8 text",
        ),
        (
            "p:has_permission('player.move\\0')",
            "permission must be nonempty UTF-8 text",
        ),
        ("p.has_permission({}, 'player.move')", "bad argument"),
    ] {
        let registry = prepared(&format!("local unused = {expression} return c:allow()"));
        let err = run(&registry).unwrap_err();
        assert_eq!(err.module, "test.luau");
        assert_eq!(err.event, "on_command");
        assert!(err.message.contains(message), "{expression}: {err}");
    }
    for statement in [
        "p.gm_active = true",
        "p.has_permission = function() return true end",
        "c.target = 'someone else'",
        "c.destination = {}",
        "c.destination.x = 0",
        "local unused = c.destination.bad_field",
    ] {
        assert!(
            run(&prepared(&format!("{statement} return c:allow()"))).is_err(),
            "{statement}"
        );
    }
    assert_eq!(run(&valid).unwrap(), MoveDecision::Allow { zen: 0 });
}

#[test]
fn native_move_is_opt_in_and_requires_resolved_context() {
    let module = compile("MUna.on_command('move',function(p,c) return c:allow() end)");
    let generic =
        CommandRegistry::prepare(&[&module], CLASSES, Default::default(), limits()).unwrap();
    let no_move = CommandRegistry::prepare(&[], CLASSES, Default::default(), limits()).unwrap();
    assert!(no_move.resolve("/move").is_none());
    let actor = hero();
    let gm = GmContext {
        gm_active: false,
        permissions: &[],
    };
    assert!(
        generic
            .resolve("/move")
            .unwrap()
            .execute(online(&actor), limits())
            .is_err()
    );
    assert!(
        generic
            .resolve("/move")
            .unwrap()
            .execute_move(online(&actor), gm, MOVE, limits())
            .is_err()
    );

    let alias_only = compile("MUna.on_command('go', {aliases={'move'}}, function() end)");
    for modules in [&[][..], &[&alias_only][..]] {
        let Err(err) =
            CommandRegistry::prepare_with_move(modules, CLASSES, Default::default(), limits())
        else {
            panic!("expected missing move filter error");
        };
        assert!(
            err.message
                .contains("native move requires a registered move filter"),
            "{err}"
        );
    }
    let Err(collision) = CommandRegistry::prepare_with_move(
        &[&module, &alias_only],
        CLASSES,
        Default::default(),
        limits(),
    ) else {
        panic!("expected move alias collision");
    };
    assert!(collision.message.contains("duplicate move"), "{collision}");
    let native = CommandRegistry::prepare_with_move(
        &[&module],
        CLASSES,
        CommandConfig {
            aliases: &[("move", &["viajar"])],
            ..Default::default()
        },
        limits(),
    )
    .unwrap();
    assert!(native.resolve("/viajar").unwrap().has_filter());
    assert!(
        native
            .resolve("/viajar")
            .unwrap()
            .execute(online(&actor), limits())
            .is_err()
    );
    assert!(
        native
            .resolve("/reset")
            .unwrap()
            .execute_move(online(&actor), gm, MOVE, limits())
            .is_err()
    );
    let mut expired = limits();
    expired.deadline = std::time::Instant::now();
    let err = native
        .resolve("/viajar")
        .unwrap()
        .execute_move(online(&actor), gm, MOVE, expired)
        .unwrap_err();
    assert!(
        err.message.contains("execution time limit exceeded"),
        "{err}"
    );

    let disabled = CommandRegistry::prepare_with_move(
        &[&module],
        CLASSES,
        CommandConfig {
            aliases: &[("move", &["viajar"])],
            disabled: &["move"],
            ..Default::default()
        },
        limits(),
    )
    .unwrap();
    assert!(disabled.resolve("/move").is_none() && disabled.resolve("/viajar").is_none());
}

#[test]
fn move_declarations_describe_only_the_opted_in_filter() {
    let types = muna::move_command_declarations(CLASSES);
    for member in [
        "name: \"move\"",
        "read gm_active: boolean",
        "read has_permission:",
        "read target: string?",
        "read allow_with_zen_cost:",
        "read destination: MoveDestination",
        "read map: string",
        "read x: number",
        "read y: number",
    ] {
        assert!(types.contains(member), "{member}");
    }
    for types in [
        command_declarations(CLASSES),
        muna::reset_declarations(CLASSES),
    ] {
        assert!(!types.contains("gm_active") && !types.contains("MoveDestination"));
    }
}

#[test]
fn move_filter_proposes_a_zen_cost_only_for_self_travel() {
    let actor = hero();
    let run = |body: &str, target: Option<&str>| {
        let script = format!("MUna.on_command('move',function(p,c) {body} end)");
        let module = compile(&script);
        let routes =
            CommandRegistry::prepare_with_move(&[&module], CLASSES, Default::default(), limits())
                .unwrap();
        let line = if target.is_some() {
            "/move Ana Lorencia 125 130"
        } else {
            "/move Lorencia"
        };
        routes.resolve(line).unwrap().execute_move(
            online(&actor),
            GmContext {
                gm_active: target.is_some(),
                permissions: &[(MOVE_PERMISSION, true)],
            },
            MoveContext { target, ..MOVE },
            limits(),
        )
    };
    for (arg, zen) in [("0", 0), ("2000", 2000), ("4294967295", u32::MAX)] {
        let decision = run(&format!("return c:allow_with_zen_cost({arg})"), None).unwrap();
        assert_eq!(decision, MoveDecision::Allow { zen });
    }
    assert_eq!(
        run("return c:deny('viaje restringido')", None).unwrap(),
        MoveDecision::Deny("viaje restringido".into()),
    );
    assert_eq!(actor.zen, 8_000_000);
    for arg in ["-1", "1.5", "'2000'", "4294967296", "0/0", "1/0"] {
        let err = run(&format!("return c:allow_with_zen_cost({arg})"), None).unwrap_err();
        assert!(
            err.message
                .contains("invalid unsigned integer for Zen cost"),
            "{arg}: {err}"
        );
    }
    for body in [
        "return c:allow_with_zen_cost()",
        "return c:allow_with_zen_cost(2000, nil)",
        "return c.allow_with_zen_cost({}, 2000)",
        "c:allow_with_zen_cost(2000) return c:deny('too late')",
        "return c:allow_with_zen_cost(2000), nil",
    ] {
        assert!(run(body, None).is_err(), "{body}");
    }
    let err = run("return c:allow_with_zen_cost(0)", Some("Ana")).unwrap_err();
    assert!(
        err.message
            .contains("allow_with_zen_cost requires self-travel"),
        "{err}"
    );
}
