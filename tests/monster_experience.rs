use std::{
    num::{NonZeroU16, NonZeroU32, NonZeroUsize},
    time::{Duration, Instant},
};

use muna::{
    ExperienceContributor, ExperienceDivision, ExperienceMember, ExperienceRecipient,
    ExperienceRoll, ExperienceShare, Limits, ListenerError, Module, MonsterExperience,
    MonsterExperienceProposal, monster_experience_declarations,
};

fn limits() -> Limits {
    Limits {
        memory_bytes: NonZeroUsize::new(4 * 1024 * 1024).unwrap(),
        deadline: Instant::now() + Duration::from_secs(5),
    }
}

fn recipient(ordinal: u16) -> ExperienceRecipient {
    ExperienceRecipient(NonZeroU16::new(ordinal).unwrap())
}

fn member(ordinal: u16, level: u16, class_key: &str) -> ExperienceMember<'_> {
    ExperienceMember {
        recipient: recipient(ordinal),
        level: NonZeroU16::new(level).unwrap(),
        class_key,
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
        "MUna.on_monster_experience(function(kill) {body} end)"
    ))
}

fn no_rolls(roll: ExperienceRoll) -> u16 {
    panic!("unexpected roll: {roll:?}")
}

fn individual(rule: &Module) -> Result<MonsterExperienceProposal, ListenerError> {
    let contributions = contributions();
    let kill = kill(&contributions, ExperienceDivision::Individual);
    rule.monster_experience(&kill, |_| 0, limits())
}

fn grouped(rule: &Module) -> Result<MonsterExperienceProposal, ListenerError> {
    let (contributions, party) = (contributions(), party());
    let kill = kill(&contributions, ExperienceDivision::Party(&party));
    rule.monster_experience(&kill, |_| 0, limits())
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
            no_rolls,
            limits(),
        )
        .unwrap();
    assert_eq!(alone.shares, shares(&[(1, 24), (2, 24)]));
    assert_eq!(alone.party_total, None);

    let party = party();
    let together = rule
        .monster_experience(
            &kill(&contributions, ExperienceDivision::Party(&party)),
            no_rolls,
            limits(),
        )
        .unwrap();
    assert_eq!(together.shares, shares(&[(2, 14), (3, 14)]));
    assert_eq!(together.party_total, Some(24));

    let nobody = rule
        .monster_experience(
            &kill(&contributions, ExperienceDivision::Party(&[])),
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
         assert(first.class_key == 'dark_knight') \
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
         assert(kill.party_members[2].class_key == 'fairy_elf') \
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
        ("local x = classes.dark_knight", "nil"),
        ("local x = math.floor(1.5)", "nil"),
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
        ("kill:roll_for(1) kill:roll_for(1)", "already requested"),
        ("kill:party_roll()", "only in party mode"),
        ("kill:roll_for(3)", "not a contributor"),
        ("kill:roll_for(0)", "recipient"),
        ("kill:roll_for(65536)", "recipient"),
        ("kill:roll_for(1.5)", "recipient"),
        ("kill:roll_for('1')", "recipient"),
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
        ("kill:party_roll() kill:party_roll()", "already requested"),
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
            .monster_experience(&empty, no_rolls, limits())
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
            rule.monster_experience(&kill, |_| value, limits())
                .unwrap_err(),
            "host roll must be between 0 and 32767",
            "roll",
        );
    }
}

#[test]
fn a_slow_host_roll_rejects_the_late_proposal() {
    let rule = formula(&format!("kill:roll_for(1) return {INDIVIDUAL}"));
    let contributions = contributions();
    let kill = kill(&contributions, ExperienceDivision::Individual);
    let short = Limits {
        deadline: Instant::now() + Duration::from_millis(200),
        ..limits()
    };
    assert_rejected(
        rule.monster_experience(
            &kill,
            |_| {
                std::thread::sleep(Duration::from_millis(250));
                0
            },
            short,
        )
        .unwrap_err(),
        "time limit exceeded",
        "slow roll",
    );
}

#[test]
fn a_share_and_the_party_total_accept_exact_unsigned_integers() {
    for (text, value) in [
        ("0", 0),
        ("-0.0", 0),
        ("2^53", 1 << 53),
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
        "-1", "0.5", "'3'", "0/0", "1/0", "-1/0", "2^64", "2^65", "true", "{}", "nil",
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
        ("{ shares = {}, extra = 1 }", "unknown proposal member"),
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
            "unknown share member",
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
fn a_returned_metatable_cannot_supply_members() {
    // The profile has no setmetatable. Borrowed views are the only tables with one.
    let rule = formula("return { shares = { kill.contributions[1] } }");
    assert_rejected(
        individual(&rule).unwrap_err(),
        "plain share table",
        "borrowed view",
    );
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
            rule.monster_experience(&facts, no_rolls, limits())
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
        ("MUna.on_death_zen_loss(function() end)", "nil"),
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
        rule.monster_experience(&facts, no_rolls, expired)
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
                .monster_experience(&facts, no_rolls, short)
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
    let profile = monster_experience_declarations();
    for alias in [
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
}
