use muna::{
    BoxContext, BoxEntryAdjustment, BoxMode, BoxTable, BoxTables, Limits, Module, RewardSettings,
    RewardSource,
};
use std::{
    collections::BTreeSet,
    num::NonZeroUsize,
    time::{Duration, Instant},
};

const ITEMS: &[&str] = &["kris", "short_sword", "dark_raven"];

fn limits() -> Limits {
    Limits {
        memory_bytes: NonZeroUsize::new(4 * 1024 * 1024).unwrap(),
        deadline: Instant::now() + Duration::from_secs(3),
    }
}

fn module(source: &str) -> Module {
    Module::compile("events.luau", source, limits().deadline).unwrap()
}

#[test]
fn reward_examples_propose_one_group_or_item() {
    let cases = [
        (
            include_str!("../examples/reward-ancient.luau"),
            &["ancient"][..],
            RewardSource::Group("ancient".into()),
            None,
            None,
        ),
        (
            include_str!("../examples/reward-excellent.luau"),
            &["weapons"][..],
            RewardSource::Group("weapons".into()),
            Some(7),
            Some(3),
        ),
        (
            include_str!("../examples/reward-fixed.luau"),
            &[][..],
            RewardSource::Item("kris".into()),
            None,
            None,
        ),
    ];
    for (source, groups, expected, level, excellent_count) in cases {
        let proposal = module(source)
            .on_win(ITEMS, groups, limits())
            .unwrap()
            .unwrap();
        assert_eq!(proposal.source, expected);
        assert_eq!(
            proposal.settings,
            RewardSettings {
                level,
                excellent_count
            }
        );
        assert_eq!(proposal.line, if groups == ["ancient"] { 4 } else { 3 });
    }
}

#[test]
fn example_box_proposes_a_table_and_multiplier_for_each_context() {
    let entries = BTreeSet::from(["kris", "short_sword", "dark_raven"]);
    let tables = BoxTables {
        mode: BoxMode::Grouped,
        base: BoxTable::Percentages(&entries),
        variants: [("festival", BoxTable::Percentages(&entries))].into(),
    };
    let script = module(include_str!("../examples/kundun-event.luau"));
    for (festival_active, is_vip, selection, multiple) in [
        (false, false, None, None),
        (false, true, None, Some(1.5)),
        (true, false, Some("festival"), None),
        (true, true, Some("festival"), Some(1.5)),
    ] {
        let proposal = script
            .on_box_open(
                ITEMS,
                &tables,
                BoxContext {
                    events: &[("festival", festival_active)],
                    is_vip,
                },
                limits(),
            )
            .unwrap();
        assert_eq!(proposal.table.as_deref(), selection);
        assert_eq!(proposal.item_chance_multiplier, multiple);
        assert!(proposal.entries.is_empty());
    }
}

fn reward_rule(body: &str) -> Module {
    module(&format!(
        "MUna.on_win(function(winner, rewards, items)\n{body}\nend)"
    ))
}

#[test]
fn reward_settings_are_copied_and_a_policy_may_skip_the_reward() {
    let rule = reward_rule(
        r#"
        local settings = { level = 0, excellent_count = 255 }
        assert(items.kris.key == "kris")
        winner:give(items.kris, settings)
        settings.level = 7
        settings.excellent_count = nil
    "#,
    );
    let proposal = rule.on_win(ITEMS, &[], limits()).unwrap().unwrap();
    assert_eq!(
        proposal.settings,
        RewardSettings {
            level: Some(0),
            excellent_count: Some(255)
        }
    );
    assert_eq!(reward_rule("").on_win(ITEMS, &[], limits()).unwrap(), None);
}

#[test]
fn invalid_rewards_discard_the_whole_proposal() {
    for (body, expected) in [
        (
            "winner:give(rewards.weapons)",
            "item definition from this call",
        ),
        (
            "winner:give_random(items.kris)",
            "reward group from this call",
        ),
        ("winner.give({}, items.kris)", "invalid receiver for give"),
        (
            "winner:give({key = 'kris'})",
            "item definition from this call",
        ),
        (
            "winner:give(items.kris, { luck = 1 })",
            "unknown reward setting luck",
        ),
        (
            "winner:give(items.kris, { level = '7' })",
            "invalid unsigned integer for level",
        ),
        (
            "winner:give(items.kris, { excellent_count = 1.5 })",
            "invalid unsigned integer for excellent_count",
        ),
        (
            "winner:give(items.kris, { level = 256 })",
            "invalid unsigned integer for level",
        ),
        ("winner:give(items.kris, nil, nil)", "too many arguments"),
        (
            "winner:give(items.kris); winner:give_random(rewards.weapons)",
            "already has a reward proposal",
        ),
        (
            "winner:give(items.kris); error('after proposal')",
            "after proposal",
        ),
        (
            "winner:give(items.kris); return nil",
            "must not return values",
        ),
        (
            "MUna.on_box_open(function() end)",
            "attempt to call a nil value",
        ),
        (
            "winner:give(items.kirs)",
            "unknown items.kirs; did you mean items.kris?",
        ),
        (
            "winner:give_random(rewards.wepaons)",
            "unknown rewards.wepaons; did you mean rewards.weapons?",
        ),
    ] {
        let err = reward_rule(body)
            .on_win(ITEMS, &["weapons"], limits())
            .unwrap_err();
        assert_eq!(err.event, "on_win");
        assert!(err.message.contains(expected), "{body}: {err}");
        if expected != "must not return values" {
            assert!(err.message.contains("events.luau:"), "{body}: {err}");
        }
    }
}

#[test]
fn reward_handles_are_fresh_and_come_from_the_current_host_catalog() {
    let rule = module(
        r#"
        local previous
        MUna.on_win(function(winner, rewards, items)
            assert(previous == nil)
            previous = items.kris
            winner:give(previous)
        end)
    "#,
    );
    let source = RewardSource::Item("kris".into());
    assert_eq!(
        rule.on_win(ITEMS, &[], limits()).unwrap().unwrap().source,
        source
    );
    assert!(
        rule.on_win(&ITEMS[1..], &[], limits())
            .unwrap_err()
            .message
            .contains("unknown items.kris")
    );
    assert_eq!(
        rule.on_win(ITEMS, &[], limits()).unwrap().unwrap().source,
        source
    );

    let rule = module(
        r#"
        local register = MUna.on_win
        register(function(winner, rewards, items)
            winner:give(items.kris)
            register(function() end)
        end)
    "#,
    );
    assert!(
        rule.on_win(ITEMS, &[], limits())
            .unwrap_err()
            .message
            .contains("destructed")
    );
}

fn loot_rule(body: &str) -> Module {
    module(&format!(
        "MUna.on_box_open(function(box, loot, items, context)\n{body}\nend)"
    ))
}

#[test]
fn box_entry_edits_follow_the_selected_table_and_mode() {
    let base = BTreeSet::from(["kris", "short_sword"]);
    let festival = BTreeSet::from(["kris", "dark_raven"]);
    let mut tables = BoxTables {
        mode: BoxMode::Grouped,
        base: BoxTable::Percentages(&base),
        variants: [("festival", BoxTable::Weights(&festival))].into(),
    };
    let result = loot_rule(
        r#"
        assert(items.dark_raven.key == "dark_raven")
        loot:use_table(loot.tables.festival)
        loot:set_weight(items.dark_raven, 1.5)
        loot:multiply_item_chance(2)
        loot:multiply_item_chance(0.75)
    "#,
    )
    .on_box_open(ITEMS, &tables, BoxContext::default(), limits())
    .unwrap();
    assert_eq!(result.table.as_deref(), Some("festival"));
    assert_eq!(result.item_chance_multiplier, Some(1.5));
    assert_eq!(
        result.entries,
        [("dark_raven".into(), BoxEntryAdjustment::Weight(1.5))].into()
    );

    let rule = loot_rule("loot:set_chance_percent(items.kris, 0.01)");
    assert_eq!(
        rule.on_box_open(ITEMS, &tables, BoxContext::default(), limits())
            .unwrap()
            .entries,
        [("kris".into(), BoxEntryAdjustment::ChancePercent(0.01))].into()
    );
    tables.mode = BoxMode::Absolute;
    tables.variants.clear();
    let result = rule
        .on_box_open(ITEMS, &tables, BoxContext::default(), limits())
        .unwrap();
    assert_eq!(result.table, None);
    assert_eq!(
        result.entries,
        [("kris".into(), BoxEntryAdjustment::ChancePercent(0.01))].into()
    );
}

#[test]
fn invalid_loot_edits_discard_the_whole_proposal() {
    let base = BTreeSet::from(["kris", "short_sword"]);
    let festival = BTreeSet::from(["dark_raven"]);
    let mut tables = BoxTables {
        mode: BoxMode::Grouped,
        base: BoxTable::Percentages(&base),
        variants: [("festival", BoxTable::Weights(&festival))].into(),
    };
    for (body, expected) in [
        ("loot:use_table(items.kris)", "variant of this box"),
        (
            "loot:use_table(loot.tables['another_box'])",
            "unknown loot.tables.another_box",
        ),
        (
            "loot:use_table(loot.tables.festival); loot:use_table(loot.tables.festival)",
            "already selected",
        ),
        (
            "loot:multiply_item_chance(1); loot:use_table(loot.tables.festival)",
            "before making adjustments",
        ),
        (
            "loot:set_chance_percent(items.kris, 100); loot:use_table(loot.tables.festival)",
            "before making adjustments",
        ),
        (
            "loot:set_weight(items.kris, 1)",
            "incompatible with the selected table",
        ),
        (
            "loot:use_table(loot.tables.festival); loot:set_chance_percent(items.dark_raven, 1)",
            "incompatible with the selected table",
        ),
        (
            "loot:use_table(loot.tables.festival); loot:set_weight(items.kris, 1)",
            "absent from the selected loot table",
        ),
        (
            "loot:use_table(loot.tables.festival); loot:set_weight(items.dark_raven, 0)",
            "weight must be positive",
        ),
        (
            "loot:set_chance_percent(items.kris, 101)",
            "between 0 and 100",
        ),
        (
            "loot:set_chance_percent(items.kris, '1')",
            "must be a finite number",
        ),
        (
            "loot:set_chance_percent(items.kris, 0/0)",
            "must be a finite number",
        ),
        ("loot:multiply_item_chance(-1)", "finite and nonnegative"),
        ("loot:multiply_item_chance(1/0)", "must be a finite number"),
        (
            "loot:multiply_item_chance(1e308); loot:multiply_item_chance(1e308)",
            "finite and nonnegative",
        ),
        ("loot.multiply_item_chance(box, 1)", "invalid receiver"),
        ("context.is_vip = true", "readonly"),
        (
            "loot:multiply_item_chance(1.5); error('after edit')",
            "after edit",
        ),
        (
            "loot:multiply_item_chance(1.5); return nil",
            "must not return values",
        ),
    ] {
        let err = loot_rule(body)
            .on_box_open(ITEMS, &tables, BoxContext::default(), limits())
            .unwrap_err();
        assert_eq!(err.event, "on_box_open");
        assert!(err.message.contains(expected), "{body}: {err}");
        if expected != "must not return values" {
            assert!(err.message.contains("events.luau:"), "{body}: {err}");
        }
    }
    tables.mode = BoxMode::Absolute;
    tables.variants.clear();
    let err = loot_rule("loot:multiply_item_chance(1.5)")
        .on_box_open(ITEMS, &tables, BoxContext::default(), limits())
        .unwrap_err();
    assert!(err.message.contains("requires grouped mode"), "{err}");
}

#[test]
fn an_interrupted_evaluation_discards_every_edit_and_the_next_opening_starts_clean() {
    let items = BTreeSet::from(["kris"]);
    let tables = BoxTables {
        mode: BoxMode::Grouped,
        base: BoxTable::Percentages(&items),
        variants: [("festival", BoxTable::Percentages(&items))].into(),
    };
    let rule = loot_rule(
        r#"
        if context.events.festival.active then
            loot:use_table(loot.tables.festival)
            loot:set_chance_percent(items.kris, 100)
            while true do end
        end
    "#,
    );
    let err = rule
        .on_box_open(
            ITEMS,
            &tables,
            BoxContext {
                events: &[("festival", true)],
                is_vip: false,
            },
            Limits {
                deadline: Instant::now() + Duration::from_millis(100),
                ..limits()
            },
        )
        .unwrap_err();
    assert!(err.message.contains("time limit exceeded"), "{err}");
    let next = rule
        .on_box_open(
            ITEMS,
            &tables,
            BoxContext {
                events: &[("festival", false)],
                is_vip: false,
            },
            limits(),
        )
        .unwrap();
    assert_eq!(next, muna::BoxProposal::default());
}

#[test]
fn box_context_uses_only_named_events_authorized_by_the_host() {
    let entries = BTreeSet::from(["kris"]);
    let tables = BoxTables {
        mode: BoxMode::Grouped,
        base: BoxTable::Percentages(&entries),
        variants: Default::default(),
    };
    let rule = loot_rule(
        r#"
        assert(context.events.tournament.active == false)
        assert(context.events.anniversary.active == true)
        assert(context.is_vip == true)
    "#,
    );
    let context = BoxContext {
        events: &[("tournament", false), ("anniversary", true)],
        is_vip: true,
    };
    assert_eq!(
        rule.on_box_open(ITEMS, &tables, context, limits()).unwrap(),
        muna::BoxProposal::default(),
    );
    let err = rule
        .on_box_open(ITEMS, &tables, BoxContext::default(), limits())
        .unwrap_err();
    assert!(
        err.message.contains("unknown context.events.tournament"),
        "{err}"
    );
}

#[test]
fn proposal_item_references_expose_only_the_catalog_key() {
    let entries = BTreeSet::from(["kris"]);
    let tables = BoxTables {
        mode: BoxMode::Absolute,
        base: BoxTable::Percentages(&entries),
        variants: Default::default(),
    };
    for (body, member) in [
        ("local _ = items.kris.durability", "durability"),
        ("items.kris:required_strength(3)", "required_strength"),
        ("items.kris.key = 'short_sword'", "key"),
    ] {
        let reward_error = reward_rule(body).on_win(ITEMS, &[], limits()).unwrap_err();
        let box_error = loot_rule(body)
            .on_box_open(ITEMS, &tables, BoxContext::default(), limits())
            .unwrap_err();
        for err in [reward_error, box_error] {
            assert!(err.message.contains(member), "{body}: {err}");
        }
    }
}

#[test]
fn winner_and_box_profiles_register_only_one_hook_during_load() {
    let cases = [
        ("", "missing on_win"),
        ("MUna.on_win(99)", "expects exactly one function"),
        (
            "MUna.on_win(function() end, nil)",
            "expects exactly one function",
        ),
        (
            "MUna.on_win(function() end); MUna.on_win(function() end)",
            "duplicate on_win",
        ),
        (
            "MUna.on_win(function() end); return nil",
            "modules must not return values",
        ),
    ];
    let entries = BTreeSet::from(["kris"]);
    let tables = BoxTables {
        mode: BoxMode::Absolute,
        base: BoxTable::Percentages(&entries),
        variants: Default::default(),
    };
    for (source, expected) in cases {
        let err = module(source).on_win(ITEMS, &[], limits()).unwrap_err();
        assert!(err.message.contains(expected), "{source}: {err}");
        let source = source.replace("on_win", "on_box_open");
        let expected = expected.replace("on_win", "on_box_open");
        let err = module(&source)
            .on_box_open(ITEMS, &tables, BoxContext::default(), limits())
            .unwrap_err();
        assert!(err.message.contains(&expected), "{source}: {err}");
    }
}
