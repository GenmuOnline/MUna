use std::{
    num::{NonZeroU16, NonZeroUsize},
    time::{Duration, Instant},
};

use muna::{Limits, ListenerError, Module, StatLevelUp, stat_points_declarations};

const CLASSES: &[&str] = &["dark_lord", "fairy_elf"];

fn limits() -> Limits {
    Limits {
        memory_bytes: NonZeroUsize::new(4 * 1024 * 1024).unwrap(),
        deadline: Instant::now() + Duration::from_secs(5),
    }
}

fn level_up(class: &str, level: u16, default_points: u16) -> StatLevelUp<'_> {
    StatLevelUp {
        class,
        level: NonZeroU16::new(level).unwrap(),
        default_points,
    }
}

fn module(text: &str) -> Module {
    Module::compile("stat_points.luau", text, limits().deadline).unwrap()
}

fn points(rule: &Module, facts: StatLevelUp<'_>, max: u16) -> Result<u16, ListenerError> {
    rule.stat_points(&facts, CLASSES, max, limits())
}

#[test]
fn the_operator_example_adds_a_point_to_one_class_from_a_level() {
    let rule = module(include_str!("../examples/stat_points.luau"));
    rule.validate_stat_points(limits()).unwrap();
    for (class, level, default_points, expected) in [
        ("dark_lord", 220, 7, 7),
        ("dark_lord", 221, 7, 8),
        ("fairy_elf", 221, 6, 6),
    ] {
        let facts = level_up(class, level, default_points);
        assert_eq!(
            points(&rule, facts, 100).unwrap(),
            expected,
            "{class} {level}"
        );
    }
}

fn rule(body: &str) -> Module {
    module(&format!(
        "MUna.on_stat_points(function(level_up, classes) {body} end)"
    ))
}

fn dark_lord() -> StatLevelUp<'static> {
    level_up("dark_lord", 10, 7)
}

fn assert_rejected(error: ListenerError, reason: &str, case: &str) {
    assert_eq!(error.module, "stat_points.luau", "{case}: {error}");
    assert_eq!(error.event, "on_stat_points", "{case}: {error}");
    assert!(error.message.contains(reason), "{case}: {error}");
}

#[test]
fn a_rule_reads_the_facts_of_the_level_up() {
    let reads = rule(
        "assert(level_up.class == classes.dark_lord) \
         assert(level_up.class ~= classes.fairy_elf) \
         assert(level_up.class.key == 'dark_lord') \
         assert(level_up.level == 10 and level_up.default_points == 7) \
         return 1",
    );
    assert_eq!(points(&reads, dark_lord(), 100).unwrap(), 1);

    let level = rule("return level_up.level");
    for value in [1, u16::MAX] {
        let facts = level_up("fairy_elf", value, 0);
        assert_eq!(points(&level, facts, u16::MAX).unwrap(), value);
    }
    let table = rule("return level_up.default_points");
    for value in [0, u16::MAX] {
        let facts = level_up("fairy_elf", 2, value);
        assert_eq!(points(&table, facts, u16::MAX).unwrap(), value);
    }
}

#[test]
fn a_rule_cannot_change_the_level_up_or_read_unknown_members() {
    for (body, reason) in [
        ("level_up.level = 1", "readonly"),
        ("level_up.default_points = 1", "readonly"),
        ("level_up.class = classes.fairy_elf", "readonly"),
        ("level_up.bonus = 1", "readonly"),
        ("level_up.class.key = 'fairy_elf'", "attempt to"),
        ("local x = level_up.levle", "level_up.level?"),
        ("local x = level_up.points", "unknown level_up.points"),
        ("local x = level_up.class.name", "unknown class member"),
        (
            "local x = classes.dark_lrod",
            "did you mean classes.dark_lord?",
        ),
        ("classes.dark_lord = nil", "readonly"),
        ("local x = math.floor(1.5)", "attempt to index nil"),
    ] {
        let failing = rule(&format!("{body} return 1"));
        assert_rejected(
            points(&failing, dark_lord(), 100).unwrap_err(),
            reason,
            body,
        );
    }
}

#[test]
fn a_whole_number_up_to_the_maximum_of_the_call_is_accepted() {
    for (returned, max, expected) in [
        ("0", 0, 0),
        ("0", 7, 0),
        ("-0.0", 0, 0),
        ("-0.0", 7, 0),
        ("7.0", 7, 7),
        ("14 / 2", 7, 7),
        ("7", 7, 7),
        ("65535", u16::MAX, u16::MAX),
    ] {
        let fixed = rule(&format!("return {returned}"));
        assert_eq!(
            points(&fixed, dark_lord(), max).unwrap(),
            expected,
            "{returned} of {max}"
        );
    }
}

#[test]
fn any_other_result_is_rejected_whole() {
    for returned in [
        "-1",
        "-0.5",
        "0.5",
        "7.5",
        "1e-300",
        "-1e-300",
        "2^-1074",
        "1 + 2^-52",
        "1 - 2^-53",
        "0.1 + 0.2 - 0.3",
        "8",
        "65536",
        "65536 + 7",
        "2^32",
        "2^32 + 7",
        "2^63",
        "-2^63",
        "2^64",
        "'3'",
        "true",
        "nil",
        "{}",
        "{ 3 }",
        "level_up",
        "level_up.class",
        "classes",
        "function() end",
        "0/0",
        "1/0",
        "-1/0",
    ] {
        let fixed = rule(&format!("return {returned}"));
        assert_rejected(
            points(&fixed, dark_lord(), 7).unwrap_err(),
            "a whole number from 0 to 7",
            returned,
        );
    }
    for body in ["", "return", "return 1, 2", "return 1, nil"] {
        let fixed = rule(body);
        assert_rejected(
            points(&fixed, dark_lord(), 7).unwrap_err(),
            "must return one number",
            body,
        );
    }
    assert_rejected(
        points(&rule("return 1"), dark_lord(), 0).unwrap_err(),
        "a whole number from 0 to 0",
        "zero maximum",
    );
}

#[test]
fn wrong_host_classes_are_rejected_before_the_module_runs() {
    let broken = module("error('falló')");
    for (class, keys, reason) in [
        (
            "dark_lrod",
            CLASSES,
            "class \"dark_lrod\" of the level up is not in the generation's classes; \
             did you mean classes.dark_lord?",
        ),
        ("", CLASSES, "class \"\" of the level up is not in"),
        (
            "dark_lord",
            &["dark_lord", "dark_lord"][..],
            "invalid or duplicate catalog key \"dark_lord\"",
        ),
        (
            "dark_lord",
            &["dark_lord", ""][..],
            "invalid or duplicate catalog key \"\"",
        ),
    ] {
        let error = broken
            .stat_points(&level_up(class, 2, 5), keys, 7, limits())
            .unwrap_err();
        assert!(error.message.starts_with("validation: "), "{error}");
        assert_eq!(error.message.matches("runtime error").count(), 1, "{error}");
        assert!(!error.message.contains("traceback"), "{error}");
        assert_rejected(error, reason, class);
    }
}

#[test]
fn an_error_names_the_phase_and_the_source_line() {
    for (text, phase) in [
        ("error('falló')", "load: "),
        (
            "MUna.on_stat_points(function() error('falló') end)",
            "call: ",
        ),
        ("MUna.on_stat_points(function() return -1 end)", "decode: "),
    ] {
        let error = points(&module(text), dark_lord(), 7).unwrap_err();
        assert!(error.message.starts_with(phase), "{phase}: {error}");
        assert_rejected(error, "stat_points.luau:1", phase);
    }
    for body in ["return 8", "return", "error('sin puntos')"] {
        let failing = module(&format!("\nMUna.on_stat_points(function() {body} end)"));
        assert_rejected(
            points(&failing, dark_lord(), 7).unwrap_err(),
            "stat_points.luau:2",
            body,
        );
    }
    let rejected = module("error('falló')")
        .validate_stat_points(limits())
        .unwrap_err();
    assert!(rejected.message.starts_with("load: "), "{rejected}");
}

#[test]
fn invalid_registration_is_rejected_before_and_during_evaluation() {
    let twice = "local f = function() return 1 end \
                 MUna.on_stat_points(f) MUna.on_stat_points(f)";
    for (text, reason) in [
        ("", "missing on_stat_points"),
        (twice, "duplicate on_stat_points"),
        ("MUna.on_stat_points()", "expects one function"),
        ("MUna.on_stat_points(7)", "expects one function"),
        (
            "MUna.on_stat_points(function() end, 1)",
            "expects one function",
        ),
        (
            "MUna.on_stat_points(function() end) return 1",
            "must not return values",
        ),
        (
            "MUna.on_monster_experience(function() end)",
            "attempt to call a nil value",
        ),
    ] {
        let invalid = module(text);
        let rejected = invalid.validate_stat_points(limits()).unwrap_err();
        assert_rejected(rejected, reason, text);
        assert_rejected(points(&invalid, dark_lord(), 7).unwrap_err(), reason, text);
    }
    let late = rule("MUna.on_stat_points(function() end) return 1");
    late.validate_stat_points(limits()).unwrap();
    assert_rejected(
        points(&late, dark_lord(), 7).unwrap_err(),
        "destructed",
        "late registration",
    );
}

#[test]
fn budgets_apply_to_loading_and_to_the_call() {
    let expired = Limits {
        deadline: Instant::now(),
        ..limits()
    };
    let fixed = rule("return 1");
    assert_rejected(
        fixed.validate_stat_points(expired).unwrap_err(),
        "time limit exceeded",
        "validate",
    );
    assert_rejected(
        fixed
            .stat_points(&dark_lord(), CLASSES, 7, expired)
            .unwrap_err(),
        "time limit exceeded",
        "evaluate",
    );
    for (text, phase) in [
        ("while true do end", "load: "),
        (
            "MUna.on_stat_points(function() while true do end end)",
            "call: ",
        ),
    ] {
        let compiled = module(text);
        let short = Limits {
            deadline: Instant::now() + Duration::from_millis(100),
            ..limits()
        };
        let error = compiled
            .stat_points(&dark_lord(), CLASSES, 7, short)
            .unwrap_err();
        assert!(error.message.starts_with(phase), "{text}: {error}");
        assert_rejected(error, "time limit exceeded", text);
    }
    let budget = || Limits {
        memory_bytes: NonZeroUsize::new(1024 * 1024).unwrap(),
        ..limits()
    };
    let grow = "local all = {} while true do all[#all + 1] = { 1, 2, 3 } end";
    for (text, phase) in [
        (grow.to_owned(), "load: "),
        (
            format!("MUna.on_stat_points(function() {grow} end)"),
            "call: ",
        ),
    ] {
        let error = module(&text)
            .stat_points(&dark_lord(), CLASSES, 7, budget())
            .unwrap_err();
        assert!(error.message.starts_with(phase), "{text}: {error}");
        assert_rejected(error, "memory", &text);
    }
    // The same budget reaches a rule and returns from it.
    assert_eq!(
        fixed
            .stat_points(&dark_lord(), CLASSES, 7, budget())
            .unwrap(),
        1
    );
}

#[test]
fn each_call_starts_without_state_from_earlier_calls() {
    let counting = module(
        "local calls = 0 \
         MUna.on_stat_points(function(level_up) \
             calls += 1 \
             assert(level_up.level < 400, 'rechazado') \
             return calls \
         end)",
    );
    assert_eq!(points(&counting, dark_lord(), 7).unwrap(), 1);
    let rejected = level_up("dark_lord", 400, 7);
    assert_rejected(
        points(&counting, rejected, 7).unwrap_err(),
        "rechazado",
        "level 400",
    );
    assert_eq!(points(&counting, dark_lord(), 7).unwrap(), 1);
}

#[test]
fn the_editor_profile_exposes_only_the_stat_points_hook() {
    let profile = stat_points_declarations(CLASSES);
    for alias in ["CharacterClass", "Classes", "StatLevelUp"] {
        assert!(
            profile.contains(&format!("export type {alias} = {{")),
            "{alias}"
        );
    }
    assert_eq!(profile.matches("read on_").count(), 1, "{profile}");
    assert!(profile.contains("read on_stat_points:"));
    for field in [
        "read dark_lord: CharacterClass,",
        "read fairy_elf: CharacterClass,",
        "read class: CharacterClass,",
        "read level: number,",
        "read default_points: number,",
        "(level_up: StatLevelUp, classes: Classes) -> number",
    ] {
        assert!(profile.contains(field), "{field}");
    }
}

#[test]
fn a_rule_declaring_more_than_the_profile_lends_is_rejected_at_registration() {
    for (parameters, declared) in [
        ("level_up, classes, bonus", "3"),
        ("a, b, c, d", "4"),
        ("...", "0 and `...`"),
        ("level_up, ...", "1 and `...`"),
        ("level_up, classes, ...", "2 and `...`"),
    ] {
        let text = format!("MUna.on_stat_points(function({parameters}) return 0 end)");
        let extra = module(&text);
        let reason = format!(
            "expects at most 2 parameters (level_up, classes) without `...`, \
             but the rule declares {declared}"
        );
        for error in [
            extra.validate_stat_points(limits()).unwrap_err(),
            points(&extra, dark_lord(), 7).unwrap_err(),
        ] {
            assert!(error.message.starts_with("load: "), "{text}: {error}");
            assert!(
                error.message.contains("stat_points.luau:1"),
                "{text}: {error}"
            );
            assert_rejected(error, &reason, &text);
        }
    }
    for parameters in ["", "level_up", "level_up, classes"] {
        let accepted = module(&format!(
            "MUna.on_stat_points(function({parameters}) return 3 end)"
        ));
        accepted.validate_stat_points(limits()).unwrap();
        assert_eq!(
            points(&accepted, dark_lord(), 7).unwrap(),
            3,
            "{parameters}"
        );
    }
}

#[test]
fn a_table_value_above_the_maximum_reaches_the_rule() {
    let above = level_up("dark_lord", 10, 9);
    assert_eq!(points(&rule("return 7"), above, 7).unwrap(), 7);
    let error = points(&rule("return level_up.default_points"), above, 7).unwrap_err();
    assert!(error.message.starts_with("decode: "), "{error}");
    assert_rejected(error, "from 0 to 7, not 9", "default above the maximum");
}

#[test]
fn a_rejection_names_what_the_rule_returned() {
    for (returned, named) in [
        ("-1", "not -1"),
        ("0.5", "not 0.5"),
        ("1e-300", "not 1e-300"),
        ("'3'", "not string"),
        ("nil", "not nil"),
        ("level_up", "not table"),
    ] {
        let fixed = rule(&format!("return {returned}"));
        assert_rejected(points(&fixed, dark_lord(), 7).unwrap_err(), named, returned);
    }
}

#[test]
fn a_class_the_generation_lacks_stops_the_rule() {
    let example = module(include_str!("../examples/stat_points.luau"));
    let facts = level_up("fairy_elf", 221, 6);
    let error = example
        .stat_points(&facts, &["fairy_elf"], 100, limits())
        .unwrap_err();
    assert!(error.message.starts_with("call: "), "{error}");
    assert_rejected(error, "unknown classes.dark_lord", "missing class");
    assert_eq!(points(&example, facts, 100).unwrap(), 6);
}

#[test]
fn two_modules_share_no_state_or_borrowed_class() {
    let keeping = module(
        "local saved, calls = nil, 0 \
         MUna.on_stat_points(function(level_up) \
             assert(saved == nil) \
             saved = level_up.class \
             calls += 1 \
             return calls \
         end)",
    );
    assert_eq!(points(&keeping, dark_lord(), 7).unwrap(), 1);
    assert_eq!(points(&rule("return 5"), dark_lord(), 7).unwrap(), 5);
    assert_eq!(points(&keeping, dark_lord(), 7).unwrap(), 1);
}

#[test]
fn a_wrong_number_of_results_names_the_count_and_the_maximum() {
    for (body, count) in [
        ("", 0),
        ("return", 0),
        ("return 1, 2", 2),
        ("return 1, nil", 2),
    ] {
        let error = points(&rule(body), dark_lord(), 7).unwrap_err();
        assert!(error.message.starts_with("decode: "), "{body}: {error}");
        let reason = format!("must return one number from 0 to 7, got {count} values");
        assert_rejected(error, &reason, body);
    }
}

#[test]
fn a_rejected_result_says_runtime_error_once() {
    let error = points(&rule("return 9"), dark_lord(), 7).unwrap_err();
    assert_eq!(
        error.message,
        "decode: runtime error: stat_points.luau:1: \
         stat points must be a whole number from 0 to 7, not 9"
    );
}
