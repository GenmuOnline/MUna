use std::{
    num::{NonZeroU16, NonZeroU32, NonZeroUsize},
    time::{Duration, Instant},
};

use muna::{
    ExperienceContributor, ExperienceDivision, ExperienceMember, ExperienceRecipient,
    ExperienceRoll, ExperienceShare, Limits, ListenerError, Module, MonsterExperience,
    MonsterExperienceProposal, monster_experience_declarations,
};

const CLASSES: &[&str] = &["dark_knight", "fairy_elf"];

fn limits() -> Limits {
    Limits {
        memory_bytes: NonZeroUsize::new(4 * 1024 * 1024).unwrap(),
        deadline: Instant::now() + Duration::from_secs(5),
    }
}

fn recipient(ordinal: u16) -> ExperienceRecipient {
    ExperienceRecipient(NonZeroU16::new(ordinal).unwrap())
}

fn member(ordinal: u16, level: u16, class: &str) -> ExperienceMember<'_> {
    ExperienceMember {
        recipient: recipient(ordinal),
        level: NonZeroU16::new(level).unwrap(),
        class,
    }
}

fn contributor(ordinal: u16, damage: u32) -> ExperienceContributor<'static> {
    ExperienceContributor {
        member: member(ordinal, 10, "dark_knight"),
        damage: NonZeroU32::new(damage).unwrap(),
    }
}

/// Recipients 1 and 2 dealt damage. Recipients 2 and 3 form the eligible party.
fn contributions() -> [ExperienceContributor<'static>; 2] {
    [contributor(1, 70), contributor(2, 30)]
}

fn party() -> [ExperienceMember<'static>; 2] {
    [member(2, 10, "dark_knight"), member(3, 12, "fairy_elf")]
}

fn kill<'a>(
    contributions: &'a [ExperienceContributor<'a>],
    division: ExperienceDivision<'a>,
) -> MonsterExperience<'a> {
    MonsterExperience {
        monster_level: 6,
        monster_max_life: NonZeroU32::new(100).unwrap(),
        finisher_level: NonZeroU16::new(20).unwrap(),
        contributions,
        division,
    }
}

fn module(text: &str) -> Module {
    Module::compile("monster_experience.luau", text, limits().deadline).unwrap()
}

fn formula(body: &str) -> Module {
    module(&format!(
        "MUna.on_monster_experience(function(kill, classes) {body} end)"
    ))
}

fn no_rolls(roll: ExperienceRoll) -> u16 {
    panic!("unexpected roll: {roll:?}")
}

fn individual(rule: &Module) -> Result<MonsterExperienceProposal, ListenerError> {
    let contributions = contributions();
    let kill = kill(&contributions, ExperienceDivision::Individual);
    rule.monster_experience(&kill, CLASSES, |_| 0, limits())
}

fn grouped(rule: &Module) -> Result<MonsterExperienceProposal, ListenerError> {
    let (contributions, party) = (contributions(), party());
    let kill = kill(&contributions, ExperienceDivision::Party(&party));
    rule.monster_experience(&kill, CLASSES, |_| 0, limits())
}

fn shares(list: &[(u16, u64)]) -> Vec<ExperienceShare> {
    list.iter()
        .map(|&(ordinal, base_experience)| ExperienceShare {
            recipient: recipient(ordinal),
            base_experience,
        })
        .collect()
}

fn assert_rejected(error: ListenerError, reason: &str, case: &str) {
    assert_eq!(error.module, "monster_experience.luau", "{case}: {error}");
    assert_eq!(error.event, "on_monster_experience", "{case}: {error}");
    assert!(error.message.contains(reason), "{case}: {error}");
}

const INDIVIDUAL: &str = "{ shares = { { recipient = 1, base_experience = 5 }, \
                          { recipient = 2, base_experience = 0 } } }";
const PARTY: &str = "{ shares = { { recipient = 2, base_experience = 5 }, \
                     { recipient = 3, base_experience = 0 } }, party_total = 5 }";

#[test]
fn the_operator_example_proposes_the_trial_values_in_both_modes() {
    let rule = module(include_str!("../examples/monster_experience.luau"));
    rule.validate_monster_experience(limits()).unwrap();
    let contributions = contributions();
    let alone = rule
        .monster_experience(
            &kill(&contributions, ExperienceDivision::Individual),
            CLASSES,
            no_rolls,
            limits(),
        )
        .unwrap();
    assert_eq!(alone.shares, shares(&[(1, 24), (2, 24)]));
    assert_eq!(alone.party_total, None);

    let party = [member(2, 10, "dark_knight"), member(3, 10, "fairy_elf")];
    let together = rule
        .monster_experience(
            &kill(&contributions, ExperienceDivision::Party(&party)),
            CLASSES,
            no_rolls,
            limits(),
        )
        .unwrap();
    assert_eq!(together.shares, shares(&[(2, 14), (3, 14)]));
    assert_eq!(together.party_total, Some(24));

    let nobody = rule
        .monster_experience(
            &kill(&contributions, ExperienceDivision::Party(&[])),
            CLASSES,
            no_rolls,
            limits(),
        )
        .unwrap();
    assert!(nobody.shares.is_empty());
    assert_eq!(nobody.party_total, Some(0));
}

#[test]
fn a_rule_reads_the_facts_of_the_kill_in_host_order() {
    let rule = formula(&format!(
        "assert(kill.mode == 'individual') \
         assert(kill.monster_level == 6 and kill.monster_max_life == 100) \
         assert(kill.finisher_level == 20) \
         assert(#kill.contributions == 2 and kill.contributions[3] == nil) \
         assert(#kill.party_members == 0) \
         local first, second = kill.contributions[1], kill.contributions[2] \
         assert(first.recipient == 1 and first.damage == 70 and first.level == 10) \
         assert(first.class == classes.dark_knight) \
         assert(second.recipient == 2 and second.damage == 30) \
         return {INDIVIDUAL}"
    ));
    assert_eq!(individual(&rule).unwrap().shares, shares(&[(1, 5), (2, 0)]));

    let rule = formula(&format!(
        "assert(kill.mode == 'party' and #kill.contributions == 2) \
         local seen = 0 \
         for index, member in ipairs(kill.party_members) do \
             assert(member.recipient == index + 1) \
             seen += 1 \
         end \
         assert(seen == 2 and kill.party_members[2].level == 12) \
         local elf = kill.party_members[2].class \
         assert(elf == classes.fairy_elf and elf ~= classes.dark_knight) \
         assert(elf.key == 'fairy_elf') \
         return {PARTY}"
    ));
    assert_eq!(grouped(&rule).unwrap().party_total, Some(5));
}

#[test]
fn a_rule_cannot_change_the_kill_or_read_unknown_members() {
    for (body, reason) in [
        ("kill.monster_level = 1", "readonly"),
        ("kill.contributions = {}", "readonly"),
        ("kill.contributions[1] = nil", "readonly"),
        ("kill.contributions[3] = kill.contributions[1]", "readonly"),
        ("kill.contributions[1].damage = 1", "readonly"),
        ("kill.party_members[1] = nil", "readonly"),
        ("local x = kill.monster_levle", "kill.monster_level?"),
        ("local x = kill.finisher", "unknown kill.finisher"),
        (
            "local x = kill.contributions[1].player",
            "unknown contribution.player",
        ),
        (
            "local x = kill.contributions.size",
            "unknown kill.contributions member",
        ),
        (
            "local x = kill.party_members.size",
            "unknown kill.party_members member",
        ),
        (
            "local x = classes.dark_knigth",
            "did you mean classes.dark_knight?",
        ),
        ("classes.dark_knight = nil", "readonly"),
        (
            "kill.contributions[1].class = classes.fairy_elf",
            "readonly",
        ),
        (
            "local x = kill.contributions[1].class.name",
            "unknown class member",
        ),
        (
            "local x = kill.contributions[1].class_key",
            "unknown contribution.class_key",
        ),
        ("local x = math.floor(1.5)", "attempt to index nil"),
    ] {
        let rule = formula(&format!("{body} return {INDIVIDUAL}"));
        assert_rejected(individual(&rule).unwrap_err(), reason, body);
    }
    let rule = formula(&format!(
        "local x = kill.party_members[1].damage return {PARTY}"
    ));
    assert_rejected(
        grouped(&rule).unwrap_err(),
        "unknown member.damage",
        "damage",
    );
}

#[test]
fn each_contributor_can_ask_for_one_roll_on_demand() {
    let rule = formula(
        "local two = kill:roll_for(2) local one = kill:roll_for(1) \
         return { shares = { { recipient = 1, base_experience = one }, \
                             { recipient = 2, base_experience = two } } }",
    );
    let contributions = contributions();
    let mut asked = Vec::new();
    let proposal = rule
        .monster_experience(
            &kill(&contributions, ExperienceDivision::Individual),
            CLASSES,
            |roll| {
                asked.push(roll);
                if asked.len() == 1 { 32_767 } else { 0 }
            },
            limits(),
        )
        .unwrap();
    assert_eq!(
        asked,
        [
            ExperienceRoll::Contributor(recipient(2)),
            ExperienceRoll::Contributor(recipient(1)),
        ]
    );
    assert_eq!(proposal.shares, shares(&[(1, 0), (2, 32_767)]));
}

#[test]
fn a_party_asks_for_one_common_roll() {
    let rule = formula(
        "local roll = kill:party_roll() \
         return { shares = { { recipient = 2, base_experience = 0 }, \
                             { recipient = 3, base_experience = 0 } }, party_total = roll }",
    );
    let (contributions, party) = (contributions(), party());
    let mut asked = Vec::new();
    let proposal = rule
        .monster_experience(
            &kill(&contributions, ExperienceDivision::Party(&party)),
            CLASSES,
            |roll| {
                asked.push(roll);
                11
            },
            limits(),
        )
        .unwrap();
    assert_eq!(asked, [ExperienceRoll::Party]);
    assert_eq!(proposal.party_total, Some(11));
}

#[test]
fn invalid_roll_requests_fail_the_evaluation() {
    for (body, reason) in [
        (
            "kill:roll_for(1) kill:roll_for(1)",
            "the roll for recipient 1 was already requested",
        ),
        ("kill:party_roll()", "only in party mode"),
        ("kill:roll_for(3)", "not a contributor"),
        ("kill:roll_for(0)", "recipient must be between 1 and 65535"),
        (
            "kill:roll_for(65536)",
            "invalid unsigned integer for recipient",
        ),
        (
            "kill:roll_for(1.5)",
            "invalid unsigned integer for recipient",
        ),
        (
            "kill:roll_for('1')",
            "invalid unsigned integer for recipient",
        ),
        ("kill:roll_for()", "one recipient"),
        ("kill:roll_for(1, 2)", "one recipient"),
        ("kill.roll_for(1)", "invalid receiver for roll_for"),
        (
            "local take = kill.roll_for take({}, 1)",
            "invalid receiver for roll_for",
        ),
    ] {
        let rule = formula(&format!("{body} return {INDIVIDUAL}"));
        assert_rejected(individual(&rule).unwrap_err(), reason, body);
    }
    for (body, reason) in [
        (
            "kill:party_roll() kill:party_roll()",
            "the party roll was already requested",
        ),
        ("kill:roll_for(2)", "only in individual mode"),
        ("kill:party_roll(1)", "no arguments"),
        ("kill.party_roll()", "invalid receiver for party_roll"),
    ] {
        let rule = formula(&format!("{body} return {PARTY}"));
        assert_rejected(grouped(&rule).unwrap_err(), reason, body);
    }
    let contributions = contributions();
    let empty = kill(&contributions, ExperienceDivision::Party(&[]));
    assert_rejected(
        formula("kill:party_roll() return { shares = {}, party_total = 0 }")
            .monster_experience(&empty, CLASSES, no_rolls, limits())
            .unwrap_err(),
        "no eligible party members",
        "empty party",
    );
}

#[test]
fn a_host_roll_outside_the_range_is_never_lent() {
    let rule = formula(&format!("kill:roll_for(1) return {INDIVIDUAL}"));
    let contributions = contributions();
    let kill = kill(&contributions, ExperienceDivision::Individual);
    for value in [32_768, u16::MAX] {
        assert_rejected(
            rule.monster_experience(&kill, CLASSES, |_| value, limits())
                .unwrap_err(),
            "host roll must be between 0 and 32767",
            "roll",
        );
    }
}

#[test]
fn a_late_roll_is_rejected_and_an_invalid_one_keeps_both_reasons() {
    let rule = module(&format!(
        "MUna.on_monster_experience(function(kill)\nkill:roll_for(1)\nreturn {INDIVIDUAL}\nend)"
    ));
    let contributions = contributions();
    let kill = kill(&contributions, ExperienceDivision::Individual);
    for (value, invalid) in [(0, false), (32_768, true)] {
        let short = Limits {
            deadline: Instant::now() + Duration::from_millis(200),
            ..limits()
        };
        let mut draws = 0;
        let error = rule
            .monster_experience(
                &kill,
                CLASSES,
                |_| {
                    draws += 1;
                    std::thread::sleep(short.deadline.saturating_duration_since(Instant::now()));
                    value
                },
                short,
            )
            .unwrap_err();
        assert_eq!(draws, 1, "{error}");
        assert_eq!(
            error
                .message
                .contains("host roll must be between 0 and 32767"),
            invalid,
            "{error}"
        );
        for fragment in ["call: ", "time limit exceeded", "monster_experience.luau:2"] {
            assert!(error.message.contains(fragment), "{fragment}: {error}");
        }
    }
}

#[test]
fn a_rejected_roll_request_never_draws_from_the_host() {
    let contributions = contributions();
    let alone = kill(&contributions, ExperienceDivision::Individual);
    for (body, drawn) in [
        ("kill:party_roll()", 0),
        ("kill:roll_for(3)", 0),
        ("kill.roll_for(1)", 0),
        ("kill:roll_for(1) kill:roll_for(1)", 1),
    ] {
        let rule = formula(&format!("{body} return {INDIVIDUAL}"));
        let mut draws = 0;
        rule.monster_experience(
            &alone,
            CLASSES,
            |_| {
                draws += 1;
                0
            },
            limits(),
        )
        .unwrap_err();
        assert_eq!(draws, drawn, "{body}");
    }
}

#[test]
fn a_failed_evaluation_discards_the_share_it_had_started() {
    let failing = formula(
        "local first = { recipient = 1, base_experience = kill:roll_for(1) } \
         if kill.monster_level == 7 then error('fallo parcial') end \
         return { shares = { first, { recipient = 2, base_experience = 3 } } }",
    );
    let other = formula(&format!("return {INDIVIDUAL}"));
    let contributions = contributions();
    let good = kill(&contributions, ExperienceDivision::Individual);
    let bad = MonsterExperience {
        monster_level: 7,
        ..good
    };
    let mut draws = 0;
    let mut draw = |_| {
        draws += 1;
        draws
    };
    assert_rejected(
        failing
            .monster_experience(&bad, CLASSES, &mut draw, limits())
            .unwrap_err(),
        "fallo parcial",
        "partial",
    );
    assert_eq!(
        individual(&other).unwrap().shares,
        shares(&[(1, 5), (2, 0)])
    );
    let proposal = failing
        .monster_experience(&good, CLASSES, &mut draw, limits())
        .unwrap();
    assert_eq!(proposal.shares, shares(&[(1, 2), (2, 3)]));
}

#[test]
fn a_party_rule_sees_the_level_of_the_finisher() {
    let rule = formula(
        "return { shares = { { recipient = 2, base_experience = 0 }, \
                             { recipient = 3, base_experience = 0 } }, \
                  party_total = kill.finisher_level }",
    );
    let (contributions, party) = (contributions(), party());
    let base = kill(&contributions, ExperienceDivision::Party(&party));
    for level in [10, 20] {
        let facts = MonsterExperience {
            finisher_level: NonZeroU16::new(level).unwrap(),
            ..base
        };
        let proposal = rule
            .monster_experience(&facts, CLASSES, no_rolls, limits())
            .unwrap();
        assert_eq!(proposal.party_total, Some(u64::from(level)));
    }
}

#[test]
fn an_empty_party_cannot_have_a_positive_total() {
    let contributions = contributions();
    let empty = kill(&contributions, ExperienceDivision::Party(&[]));
    for (total, reason) in [
        (
            "24",
            "party_total must be zero without eligible party members",
        ),
        ("-1", "party_total must be a whole number"),
        ("nil", "party_total must be a whole number"),
    ] {
        let rule = formula(&format!(
            "return {{ shares = {{}}, party_total = {total} }}"
        ));
        let error = rule
            .monster_experience(&empty, CLASSES, no_rolls, limits())
            .unwrap_err();
        assert_rejected(error, reason, total);
    }
}

#[test]
fn shares_come_back_in_the_lent_order() {
    let rule = formula(
        "return { shares = { { recipient = 2, base_experience = 7 }, \
                             { recipient = 1, base_experience = 9 } } }",
    );
    assert_eq!(individual(&rule).unwrap().shares, shares(&[(1, 9), (2, 7)]));

    let rule = formula(
        "return { shares = { { recipient = 2, base_experience = 7 }, \
                             { recipient = 3, base_experience = 9 } }, party_total = 16 }",
    );
    let contributions = contributions();
    let lent = [member(3, 10, "fairy_elf"), member(2, 10, "dark_knight")];
    let proposal = rule
        .monster_experience(
            &kill(&contributions, ExperienceDivision::Party(&lent)),
            CLASSES,
            no_rolls,
            limits(),
        )
        .unwrap();
    assert_eq!(proposal.shares, shares(&[(3, 9), (2, 7)]));
}

#[test]
fn a_host_class_outside_the_catalog_is_rejected() {
    let rule = formula("return 0");
    let strangers = [ExperienceContributor {
        member: member(4, 1, "dark_wizard"),
        damage: NonZeroU32::MIN,
    }];
    let contributions = contributions();
    let outsider = [member(5, 1, "dark_lrod")];
    for (facts, classes, who) in [
        (
            kill(&strangers, ExperienceDivision::Individual),
            CLASSES,
            "recipient 4",
        ),
        (
            kill(&contributions, ExperienceDivision::Party(&outsider)),
            CLASSES,
            "recipient 5",
        ),
    ] {
        let error = rule
            .monster_experience(&facts, classes, no_rolls, limits())
            .unwrap_err();
        assert!(error.message.contains("unknown classes."), "{error}");
        assert_rejected(error, who, who);
    }
}

#[test]
fn an_error_names_the_phase_it_happened_in() {
    let contributions = contributions();
    let alone = kill(&contributions, ExperienceDivision::Individual);
    let twice = [contributor(1, 1), contributor(1, 2)];
    let unknown = [ExperienceContributor {
        member: member(1, 1, "dark_wizard"),
        damage: NonZeroU32::MIN,
    }];
    for (text, facts, phase) in [
        ("error('falló')", alone, "load: "),
        (
            "MUna.on_monster_experience(function() error('falló') end)",
            alone,
            "call: ",
        ),
        (
            "MUna.on_monster_experience(function() return 1 end)",
            alone,
            "decode: ",
        ),
        (
            "MUna.on_monster_experience(function() end)",
            kill(&twice, ExperienceDivision::Individual),
            "validation: ",
        ),
        (
            "MUna.on_monster_experience(function() end)",
            kill(&unknown, ExperienceDivision::Individual),
            "lend: ",
        ),
    ] {
        let error = module(text)
            .monster_experience(&facts, CLASSES, no_rolls, limits())
            .unwrap_err();
        assert!(error.message.starts_with(phase), "{phase}: {error}");
    }
    let rejected = module("error('falló')")
        .validate_monster_experience(limits())
        .unwrap_err();
    assert!(rejected.message.starts_with("load: "), "{rejected}");

    let short = Limits {
        deadline: Instant::now() + Duration::from_millis(100),
        ..limits()
    };
    let late = formula("while true do end")
        .monster_experience(&alone, CLASSES, no_rolls, short)
        .unwrap_err();
    assert!(late.message.starts_with("call: "), "{late}");
    assert!(late.message.contains("time limit exceeded"), "{late}");
}

#[test]
fn a_long_returned_list_under_memory_pressure_fails_without_a_panic() {
    // A panic inside mlua when its auxiliary stack cannot grow is suspected but
    // has not been reproduced. This covers budgets around the smallest one which
    // reaches the records. Collection timing makes that boundary uneven.
    let lent: Vec<_> = (1..=256).map(|ordinal| contributor(ordinal, 1)).collect();
    let facts = kill(&lent, ExperienceDivision::Individual);
    for length in [2_u16, 63, 64, 65, 256] {
        let rule = formula(&format!(
            "local all = {{}} for i = 1, {length} do all[i] = {{}} end \
             all[1] = kill.contributions[1] return {{ shares = all }}"
        ));
        let run = |bytes: usize| {
            let budget = Limits {
                memory_bytes: NonZeroUsize::new(bytes).unwrap(),
                ..limits()
            };
            rule.monster_experience(&facts, CLASSES, no_rolls, budget)
                .unwrap_err()
                .message
        };
        let (mut low, mut high) = (1, 4 * 1024 * 1024);
        while high - low > 256 {
            let middle = low + (high - low) / 2;
            if run(middle).contains("plain share") {
                high = middle;
            } else {
                low = middle;
            }
        }
        for bytes in (high - 8 * 1024..=high + 256).step_by(256) {
            let message = run(bytes).to_lowercase();
            assert!(
                ["plain share", "memory", "stack"]
                    .iter()
                    .any(|reason| message.contains(reason)),
                "{length} {bytes}: {message}"
            );
        }
    }
    let clean = formula(&format!("return {INDIVIDUAL}"));
    assert_eq!(
        individual(&clean).unwrap().shares,
        shares(&[(1, 5), (2, 0)])
    );
}

#[test]
fn a_share_and_the_party_total_accept_exact_unsigned_integers() {
    for (text, value) in [
        ("0", 0),
        ("-0.0", 0),
        ("2^53", 1 << 53),
        ("2^53 + 1", 1 << 53),
        ("2^62", 1 << 62),
        ("2^63", 1 << 63),
        ("2^64 - 2048", u64::MAX - 2047),
    ] {
        let alone = formula(&format!(
            "return {{ shares = {{ {{ recipient = 1, base_experience = {text} }}, \
                                  {{ recipient = 2, base_experience = 1 }} }} }}"
        ));
        assert_eq!(
            individual(&alone).unwrap().shares,
            shares(&[(1, value), (2, 1)]),
            "{text}"
        );
        let together = formula(&format!(
            "return {{ shares = {{ {{ recipient = 2, base_experience = 1 }}, \
                                  {{ recipient = 3, base_experience = 1 }} }}, \
                       party_total = {text} }}"
        ));
        assert_eq!(
            grouped(&together).unwrap().party_total,
            Some(value),
            "{text}"
        );
    }
}

#[test]
fn one_invalid_amount_rejects_the_whole_proposal() {
    for text in [
        "-1",
        "0.5",
        "1e-300",
        "-1e-300",
        "2^-1074",
        "1 + 2^-52",
        "2^51 + 0.5",
        "0.1 + 0.2 - 0.3",
        "'3'",
        "0/0",
        "1/0",
        "-1/0",
        "2^64",
        "2^65",
        "true",
        "{}",
        "nil",
    ] {
        let share = formula(&format!(
            "return {{ shares = {{ {{ recipient = 1, base_experience = 1 }}, \
                                  {{ recipient = 2, base_experience = {text} }} }} }}"
        ));
        assert_rejected(individual(&share).unwrap_err(), "base_experience", text);
        let total = formula(&format!(
            "return {{ shares = {{ {{ recipient = 2, base_experience = 1 }}, \
                                  {{ recipient = 3, base_experience = 1 }} }}, \
                       party_total = {text} }}"
        ));
        assert_rejected(grouped(&total).unwrap_err(), "party_total", text);
    }
}

#[test]
fn a_malformed_proposal_is_rejected() {
    let one = "{ recipient = 1, base_experience = 1 }";
    let two = "{ recipient = 2, base_experience = 1 }";
    for (returned, reason) in [
        ("", "must return one proposal"),
        (&format!("{INDIVIDUAL}, 1"), "must return one proposal"),
        ("nil", "plain proposal table"),
        ("5", "plain proposal table"),
        ("kill", "plain proposal table"),
        ("{}", "plain shares table"),
        ("{ shares = 1 }", "plain shares table"),
        ("{ shares = kill.contributions }", "plain shares table"),
        (
            "{ shares = {}, party_totl = 1 }",
            "unknown proposal member \"party_totl\"; expected shares or party_total",
        ),
        ("{ shares = {}, [1] = 1 }", "unknown proposal member"),
        ("{ shares = {} }", "missing share for recipient 1"),
        (
            &format!("{{ shares = {{ {one} }} }}"),
            "missing share for recipient 2",
        ),
        (
            &format!("{{ shares = {{ {one}, {one} }} }}"),
            "duplicate share for recipient 1",
        ),
        (
            &format!("{{ shares = {{ {one}, {two}, {two} }} }}"),
            "dense list",
        ),
        (
            &format!("{{ shares = {{ [1] = {one}, [3] = {two} }} }}"),
            "dense list",
        ),
        (&format!("{{ shares = {{ [2] = {two} }} }}"), "dense list"),
        (
            &format!("{{ shares = {{ {one}, two = {two} }} }}"),
            "dense list",
        ),
        (
            &format!("{{ shares = {{ {one}, 2 }} }}"),
            "plain share table",
        ),
        (
            &format!("{{ shares = {{ {one}, kill.contributions[2] }} }}"),
            "plain share table",
        ),
        (
            &format!("{{ shares = {{ {one}, {{ recipient = 3, base_experience = 1 }} }} }}"),
            "unknown recipient 3",
        ),
        (
            &format!("{{ shares = {{ {one}, {{ recipient = 0, base_experience = 1 }} }} }}"),
            "recipient",
        ),
        (
            &format!("{{ shares = {{ {one}, {{ recipient = '2', base_experience = 1 }} }} }}"),
            "recipient",
        ),
        (
            &format!("{{ shares = {{ {one}, {{ base_experience = 1 }} }} }}"),
            "recipient",
        ),
        (
            &format!(
                "{{ shares = {{ {one}, \
                 {{ recipient = 2, base_experience = 1, bonus = 1 }} }} }}"
            ),
            "unknown share member \"bonus\"; expected recipient or base_experience",
        ),
        (
            &format!("{{ shares = {{ {one}, {two} }}, party_total = 2 }}"),
            "party_total only in party mode",
        ),
    ] {
        let rule = formula(&format!("return {returned}"));
        rule.validate_monster_experience(limits()).unwrap();
        assert_rejected(individual(&rule).unwrap_err(), reason, returned);
    }
    for (returned, reason) in [
        (INDIVIDUAL, "unknown recipient 1"),
        (
            "{ shares = { { recipient = 2, base_experience = 1 }, \
                          { recipient = 3, base_experience = 1 } } }",
            "party_total",
        ),
    ] {
        let rule = formula(&format!("return {returned}"));
        assert_rejected(grouped(&rule).unwrap_err(), reason, returned);
    }
}

#[test]
fn a_large_returned_list_is_rejected() {
    let rule = formula("local all = {} for i = 1, 50000 do all[i] = 0 end return { shares = all }");
    assert_rejected(individual(&rule).unwrap_err(), "dense list", "large list");
}

#[test]
fn an_invalid_result_and_a_failing_rule_name_the_source_line() {
    for body in ["return 1", "error('sin experiencia')"] {
        let rule = module(&format!(
            "\nMUna.on_monster_experience(function() {body} end)"
        ));
        assert_rejected(
            individual(&rule).unwrap_err(),
            "monster_experience.luau:2",
            body,
        );
    }
}

#[test]
fn inconsistent_host_facts_are_rejected() {
    let rule = formula("return 0");
    let twice = [contributor(1, 1), contributor(1, 2)];
    let same = [member(2, 1, "a"), member(2, 1, "a")];
    let contributions = contributions();
    for (facts, reason) in [
        (
            kill(&twice, ExperienceDivision::Individual),
            "duplicate contributor 1",
        ),
        (
            kill(&contributions, ExperienceDivision::Party(&same)),
            "duplicate party member 2",
        ),
    ] {
        assert_rejected(
            rule.monster_experience(&facts, CLASSES, no_rolls, limits())
                .unwrap_err(),
            reason,
            reason,
        );
    }
}

#[test]
fn invalid_registration_is_rejected_before_and_during_evaluation() {
    let twice = "local f = function() end \
                 MUna.on_monster_experience(f) MUna.on_monster_experience(f)";
    for (text, reason) in [
        ("", "missing on_monster_experience"),
        (twice, "duplicate on_monster_experience"),
        ("MUna.on_monster_experience()", "expects one function"),
        ("MUna.on_monster_experience(7)", "expects one function"),
        (
            "MUna.on_monster_experience(function() end, 1)",
            "expects one function",
        ),
        (
            "MUna.on_monster_experience(function() end) return 1",
            "must not return values",
        ),
        (
            "MUna.on_death_zen_loss(function() end)",
            "attempt to call a nil value",
        ),
    ] {
        let rule = module(text);
        let rejected = rule.validate_monster_experience(limits()).unwrap_err();
        assert_rejected(rejected, reason, text);
        assert_rejected(individual(&rule).unwrap_err(), reason, text);
    }
    let late = formula("MUna.on_monster_experience(function() end)");
    late.validate_monster_experience(limits()).unwrap();
    assert_rejected(
        individual(&late).unwrap_err(),
        "destructed",
        "late registration",
    );
}

#[test]
fn budgets_apply_to_loading_and_to_the_call() {
    let contributions = contributions();
    let facts = kill(&contributions, ExperienceDivision::Individual);
    let expired = Limits {
        deadline: Instant::now(),
        ..limits()
    };
    let rule = formula(&format!("return {INDIVIDUAL}"));
    assert_rejected(
        rule.validate_monster_experience(expired).unwrap_err(),
        "time limit exceeded",
        "validate",
    );
    assert_rejected(
        rule.monster_experience(&facts, CLASSES, no_rolls, expired)
            .unwrap_err(),
        "time limit exceeded",
        "evaluate",
    );
    for text in [
        "while true do end",
        "MUna.on_monster_experience(function() while true do end end)",
    ] {
        let short = Limits {
            deadline: Instant::now() + Duration::from_millis(100),
            ..limits()
        };
        assert_rejected(
            module(text)
                .monster_experience(&facts, CLASSES, no_rolls, short)
                .unwrap_err(),
            "time limit exceeded",
            text,
        );
    }
    let hungry = formula("local all = {} while true do all[#all + 1] = { 1, 2, 3 } end");
    assert_rejected(individual(&hungry).unwrap_err(), "memory", "allocation");
}

#[test]
fn each_call_starts_without_state_from_earlier_calls() {
    let rule = module(
        "local calls = 0 \
         MUna.on_monster_experience(function(kill) \
             calls += 1 \
             assert(kill.mode == 'individual', 'rechazado') \
             return { shares = { \
                 { recipient = 1, base_experience = calls }, \
                 { recipient = 2, base_experience = kill:roll_for(1) } } } \
         end)",
    );
    let first = individual(&rule).unwrap();
    assert_eq!(first.shares, shares(&[(1, 1), (2, 0)]));
    assert_rejected(grouped(&rule).unwrap_err(), "rechazado", "party");
    assert_eq!(individual(&rule).unwrap(), first);
}

#[test]
fn the_editor_profile_exposes_only_the_experience_hook() {
    let profile = monster_experience_declarations(CLASSES);
    for alias in [
        "CharacterClass",
        "Classes",
        "ExperienceContributor",
        "ExperienceMember",
        "MonsterExperience",
        "ExperienceShare",
        "MonsterExperienceProposal",
    ] {
        assert!(
            profile.contains(&format!("export type {alias} = {{")),
            "{alias}"
        );
    }
    assert_eq!(profile.matches("read on_").count(), 1, "{profile}");
    assert!(profile.contains("read on_monster_experience:"));
    for field in [
        "read dark_knight: CharacterClass,",
        "read fairy_elf: CharacterClass,",
        "read class: CharacterClass,",
        "(kill: MonsterExperience, classes: Classes)",
    ] {
        assert!(profile.contains(field), "{field}");
    }
}
