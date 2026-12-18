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
