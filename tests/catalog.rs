use muna::{Catalog, ItemDefinition, Module, StarterGrant};
use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

struct Kris;
impl ItemDefinition for Kris {
    fn key(&self) -> &str {
        "kris"
    }
    fn durability(&self) -> u8 {
        20
    }
    fn required_strength(&self, level: u8) -> Result<u32, String> {
        if level == 3 {
            Ok(35)
        } else {
            Err("unsupported upgrade".into())
        }
    }
}

fn run(code: &str, cap: usize) -> Result<Vec<StarterGrant>, muna::Error> {
    let module = format!("MUna.on_starter(function(kit, items, classes)\n{code}\nend)");
    let deadline = Instant::now() + Duration::from_secs(2);
    Module::compile("catalog.luau", &module, deadline)?.prepare_kit(
        Catalog {
            classes: &["dark_lord", "fairy_elf"],
            items: &[&Kris],
        },
        "dark_lord",
        cap,
        NonZeroUsize::new(4 << 20).unwrap(),
        deadline,
    )
}

#[test]
fn lends_one_class_and_copies_each_request() {
    let grants = run(
        r#"
        assert(kit.class == classes.dark_lord and kit.class ~= classes.fairy_elf)
        assert(kit.class.key=="dark_lord" and items.kris.key=="kris")
        assert(items.kris.durability==20 and items.kris:required_strength(3)==35)
        local s={level=3, durability=9, options={luck=1},slot=12}
        kit:add(items.kris,s)
        s.options.luck=0
        kit:add(items.kris,{count=2})
    "#,
        3,
    )
    .unwrap();
    assert_eq!(grants[0].item, "kris");
    assert_eq!(grants[0].options["luck"], 1);
    assert_eq!(grants[0].slot, Some(12));
    assert_eq!(grants[0].level, 3);
    assert_eq!(grants[0].durability, Some(9));
    assert_eq!(grants[1].count.get(), 2);
    assert_eq!(grants[1].durability, None);
    assert!(run("kit:add(items.kris) kit:add(items.kris,{count=2})", 2).is_err());
    assert!(run("kit:add(items.kris) error('cancel')", 2).is_err());
}
#[test]
fn rejects_forged_views_typos_and_invalid_settings() {
    for (wrong, correct) in [("classes.dark_lrod", "dark_lord"), ("items.kriss", "kris")] {
        let err = run(&format!("local v={wrong}"), 1).unwrap_err();
        assert!(
            err.message.contains(correct) && err.message.contains(":2"),
            "{err}"
        );
    }
    for stmt in [
        "kit.add({},items.kris)",
        "kit:add({key='kris'})",
        "kit:add(kit.class)",
        "kit:add(items.kris,{},false)",
        "kit.class.key='a'",
        "items.kris.key='a'",
        "local _=kit.player",
        "local _=items.kris.durabilty",
        "local _=kit.class.invalid",
        "items.kris:required_strength('3')",
        "items.kris:required_strength(3,4)",
        "items.kris:required_strength(2)",
        "local s={} s.options=s kit:add(items.kris,s)",
    ] {
        assert!(run(stmt, 10).is_err(), "{stmt}");
    }
    for setting in [
        "level=-1",
        "durability=256",
        "count=256",
        "count=0",
        "count='1'",
        "count=1.5",
        "count=1/0",
        "count=0/0",
        "count=2,slot=1",
        "options={luck=true}",
        "options={xyz=1}",
        "typo=1",
        "[1]=1",
    ] {
        assert!(
            run(&format!("kit:add(items.kris,{{{setting}}})"), 500).is_err(),
            "{setting}"
        );
    }
}

#[test]
fn grants_keep_the_luau_line_for_host_diagnostics() {
    let grants = run(
        "kit:add(items.kris)\nlocal function extra()\nkit:add(items.kris)\nend\nextra()",
        2,
    )
    .unwrap();
    assert_eq!((grants[0].line, grants[1].line), (2, 4));
}
