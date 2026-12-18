mod support;

use muna::{
    API, Module, StarterArgs, declarations,
    mlua::{self, AnyUserData, Table, UserDataFields},
};
use support::{deadline, memory, run};

struct Definition(&'static str);

fn prepare(module: &Module, lord: bool) -> Result<Vec<&'static str>, muna::Error> {
    let mut additions = Vec::new();
    let ring40 = Definition("ring_of_warrior_40");
    let ring80 = Definition("ring_of_warrior_80");
    module.run(memory(), deadline(), |lua, scope| {
        lua.register_userdata_type::<Definition>(|reg| {
            reg.add_field_method_get("key", |_, def| Ok(def.0));
        })?;
        let classes = lua.create_table()?;
        let dark_lord = lua.create_table()?;
        let elf = lua.create_table()?;
        classes.set("dark_lord", dark_lord.clone())?;
        classes.set("fairy_elf", elf.clone())?;
        let items = lua.create_table()?;
        for ring in [&ring40, &ring80] {
            items.set(ring.0, scope.create_any_userdata_ref(ring)?)?;
        }
        let kit = lua.create_table()?;
        kit.set("class", if lord { dark_lord } else { elf })?;
        kit.set(
            "add",
            scope.create_function_mut(|_, (_, item): (Table, AnyUserData)| {
                item.borrow_scoped::<Definition, _>(|value| additions.push(value.0))
            })?,
        )?;
        Ok(StarterArgs {
            kit,
            items,
            classes,
        })
    })?;
    Ok(additions)
}

#[test]
fn each_class_starts_clean() {
    let module = Module::compile(
        "welcome.luau",
        r#"
        local used = false
        MUna.on_starter(function(kit, items, classes)
            assert(not used)
            used = true
            if kit.class == classes.dark_lord then
                assert(items.ring_of_warrior_40.key == "ring_of_warrior_40")
                kit:add(items.ring_of_warrior_40)
            end
        end)
    "#,
        deadline(),
    )
    .unwrap();
    assert_eq!(prepare(&module, true).unwrap(), ["ring_of_warrior_40"]);
    assert!(prepare(&module, false).unwrap().is_empty());
}

#[test]
fn the_documented_example_uses_only_the_current_generation() {
    let module = Module::compile(
        "welcome.luau",
        include_str!("../examples/welcome.luau"),
        deadline(),
    )
    .unwrap();
    assert_eq!(
        prepare(&module, true).unwrap(),
        ["ring_of_warrior_40", "ring_of_warrior_80"]
    );
    assert!(prepare(&module, false).unwrap().is_empty());
}

#[test]
fn requires_one_registration() {
    for src in [
        "",
        "MUna.on_starter()",
        "MUna.on_starter(1)",
        "MUna.on_starter(function()end, nil)",
        "local f=function()end MUna.on_starter(f) MUna.on_starter(f)",
        "MUna.on_starter(function() MUna.on_starter(function() end) end)",
    ] {
        let message = run(src).unwrap_err().to_string();
        assert!(message.contains("on_starter"), "{src}: {message}");
    }
    run("MUna.on_starter(function(kit) assert(kit) end)").unwrap();
}

#[test]
fn rejects_return_values() {
    for src in [
        "MUna.on_starter(function()end) return false",
        "MUna.on_starter(function() return nil end)",
        "MUna.on_starter(function() return nil,1 end)",
    ] {
        let message = run(src).unwrap_err().to_string();
        assert!(message.contains("return"), "{message}");
    }
}

#[test]
fn errors_name_the_module_and_stage() {
    for (src, phase) in [
        ("local a=true\nlocal =", "compile"),
        ("local a=true\nerror('unknown campaign')", "load"),
        (
            "MUna.on_starter(function()\nerror('unknown class') end)",
            "starter",
        ),
    ] {
        let msg = run(src).unwrap_err().to_string();
        assert!(
            msg.contains("welcome.luau") && msg.contains(phase) && msg.contains(":2"),
            "{msg}"
        );
    }
}

#[test]
fn an_invalid_module_does_not_call_the_adapter() {
    let module = Module::compile("bad.luau", "local a=true", deadline()).unwrap();
    assert!(
        module
            .run(memory(), deadline(), |_, _| panic!("must register first"))
            .is_err()
    );
}

#[test]
fn the_adapter_can_reject_a_candidate() {
    let module = Module::compile("kits", "MUna.on_starter(function()end)", deadline()).unwrap();
    let err = module
        .run(memory(), deadline(), |_, _| {
            Err(mlua::Error::runtime("missing catalog"))
        })
        .unwrap_err();
    assert!(err.to_string().contains("missing catalog"));
}

#[test]
fn starter_declarations_expose_only_kit_objects() {
    assert_eq!(API, 1);
    let types = declarations(&["dark_lord"], &["kris"]);
    for field in [
        "class: CharacterClass",
        "dark_lord: CharacterClass",
        "kris: ItemDefinition",
        "add: (self: StarterKit, item: ItemDefinition",
        "on_starter",
        "required_strength",
        "count",
        "options",
    ] {
        assert!(types.contains(field), "{field}: {types}");
    }
    for forbidden in [
        "Player",
        "Winner",
        "on_win",
        "on_box_open",
        "Inventory",
        "Account",
        "ffi",
    ] {
        assert!(!types.contains(forbidden), "{forbidden}");
    }
}

#[test]
fn declares_the_starter_arguments() {
    let a = declarations(&["fairy_elf", "dark_lord"], &["kris", "short_sword"]);
    let b = declarations(&["dark_lord", "fairy_elf"], &["short_sword", "kris"]);
    assert_eq!(a, b);
    assert!(!declarations(&["fairy_elf"], &["short_sword"]).contains("kris:"));
    assert!(a.contains("kit: StarterKit, items: Items, classes: Classes"));
}

#[test]
fn catalog_keys_cannot_change_the_declarations() {
    let keys = [
        "end",
        "read",
        "kris",
        "kris",
        "x\"\n} type Bad = {",
        "back\\slash",
        "a\0b",
    ];
    let types = declarations(&[], &keys);
    assert_eq!(types.matches("kris: ItemDefinition").count(), 1);
    assert!(types.contains(r#"["end"]: ItemDefinition"#));
    assert!(!types.contains('\0') && !types.contains("\n} type Bad"));
    // Regular Luau source accepts the same type expressions as a definition file.
    let source = types.replace("declare MUna:", "local MUna:");
    Module::compile("editor.luau", &source, deadline()).unwrap();
}

#[test]
fn borrowed_objects_and_the_method_expire_even_after_an_error() {
    let class = Definition("dark_lord");
    let item = Definition("kris");
    for (outcome, succeeds) in [("", true), ("error('cancel')", false)] {
        let source = format!(
            "MUna.on_starter(function(kit, items, classes)
                assert(kit.class == classes.dark_lord)
                kit:add(items.kris)
                {outcome}
             end)"
        );
        let module = Module::compile("lifetime.luau", &source, deadline()).unwrap();
        let mut retained = None;
        let result = module.run(memory(), deadline(), |lua, scope| {
            let args = support::empty(lua, scope)?;
            let class = scope.create_any_userdata_ref(&class)?;
            let definition = scope.create_any_userdata_ref(&item)?;
            let add = scope.create_function(|_, ()| Ok(()))?;
            args.classes.set("dark_lord", class.clone())?;
            args.kit.set("class", class.clone())?;
            args.items.set("kris", definition.clone())?;
            args.kit.set("add", add.clone())?;
            // Keep a host handle to prove invalidation without relying on VM teardown.
            retained = Some((lua.clone(), class, definition, add));
            Ok(args)
        });
        assert_eq!(result.is_ok(), succeeds, "{result:?}");
        let (_lua, class, definition, add) = retained.unwrap();
        for reference in [class, definition] {
            assert!(reference.borrow_scoped::<Definition, _>(|d| d.0).is_err());
        }
        assert!(add.call::<()>(()).is_err());
    }
}

#[test]
fn a_late_failure_discards_the_private_proposal() {
    let source = "MUna.on_starter(function(kit, items)
        kit:add(items.ring_of_warrior_80)
        error('cancel after add')
    end)";
    let module = Module::compile("cancel.luau", source, deadline()).unwrap();
    let error = prepare(&module, true).unwrap_err();
    assert!(error.message.contains("cancel after add"));
}

#[test]
fn rejects_raw_nul_in_source_instead_of_running_a_prefix() {
    let registration = "MUna.on_starter(function() end)";
    let bad = format!("{registration}\n\0{registration}");
    let error = Module::compile("cut.luau", &bad, deadline())
        .err()
        .expect("invalid source");
    assert_eq!(error.phase, muna::Phase::Compile);
    assert!(error.message.contains("NUL") && error.message.contains("cut.luau:2"));
    run(r#"MUna.on_starter(function() assert(#"\0" == 1) end)"#).unwrap();
}
