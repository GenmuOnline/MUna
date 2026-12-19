use muna::{Limits, Module, PostPriceContext};
use std::{
    num::NonZeroUsize,
    time::{Duration, Instant},
};

fn limits() -> Limits {
    Limits {
        memory_bytes: NonZeroUsize::new(4 * 1024 * 1024).unwrap(),
        deadline: Instant::now() + Duration::from_secs(5),
    }
}

fn compile(source: &str) -> Module {
    Module::compile("post_price.luau", source, limits().deadline).unwrap()
}

fn context(sender_level: u16, recent_posts: u32) -> PostPriceContext {
    PostPriceContext {
        sender_level,
        recent_posts,
        window_seconds: 60,
        max_zen: 50_000,
    }
}

fn formula(body: &str) -> Module {
    compile(&format!("MUna.on_post_price(function(post) {body} end)"))
}

#[test]
fn example_prices_use_the_host_snapshot() {
    let module = compile(include_str!("../examples/post_price.luau"));
    module.validate_post_price(limits()).unwrap();
    for (input, expected) in [
        (context(80, 0), 10_000),
        (context(80, 1), 12_000),
        (context(80, 2), 14_000),
        (context(199, 0), 10_000),
        (context(200, 0), 5_000),
        (context(200, 25), 50_000),
        (context(80, 0), 10_000),
    ] {
        assert_eq!(module.post_price(input, limits()).unwrap(), expected);
    }
}

#[test]
fn alternate_formula_can_use_window_and_quote_explicit_zero() {
    let module = formula("return post.recent_posts * post.window_seconds");
    let mut input = context(1, 2);
    assert_eq!(module.post_price(input, limits()).unwrap(), 120);
    input.window_seconds = 30;
    assert_eq!(module.post_price(input, limits()).unwrap(), 60);
    input.recent_posts = 0;
    input.max_zen = 0;
    assert_eq!(module.post_price(input, limits()).unwrap(), 0);
}

#[test]
fn return_is_exactly_one_unsigned_integer_within_the_configured_cap() {
    for body in [
        "return",
        "return nil",
        "return '0'",
        "return false",
        "return {}",
        "return -1",
        "return 1.5",
        "return 1 / 0",
        "return -1 / 0",
        "return 0 / 0",
        "return 4294967296",
        "return 50001",
        "return 0, 0",
        "return 0, nil",
        "error('rule failed')",
    ] {
        let module = formula(body);
        module.validate_post_price(limits()).unwrap();
        let error = module.post_price(context(1, 0), limits()).unwrap_err();
        assert_eq!(error.module, "post_price.luau");
        assert_eq!(error.event, "on_post_price");
        assert!(
            error.message.contains(if body.starts_with("error") {
                "rule failed"
            } else {
                "Zen"
            }),
            "{body}: {error}"
        );
    }
    let input = PostPriceContext {
        max_zen: u32::MAX,
        ..context(1, 0)
    };
    assert_eq!(
        formula("return post.max_zen")
            .post_price(input, limits())
            .unwrap(),
        u32::MAX
    );
}

#[test]
fn candidate_needs_one_well_formed_registration() {
    for (source, expected) in [
        ("", "missing on_post_price"),
        ("MUna.on_post_price()", "exactly one function"),
        ("MUna.on_post_price({})", "exactly one function"),
        (
            "MUna.on_post_price(function() return 0 end, nil)",
            "exactly one function",
        ),
        (
            "local f = function() return 0 end MUna.on_post_price(f) MUna.on_post_price(f)",
            "duplicate on_post_price",
        ),
        (
            "MUna.on_post_price(function() return 0 end) return nil",
            "must not return values",
        ),
    ] {
        let module = compile(source);
        let error = module.validate_post_price(limits()).unwrap_err();
        assert!(error.message.contains(expected), "{error}");
        let error = module.post_price(context(1, 0), limits()).unwrap_err();
        assert!(error.message.contains(expected), "{error}");
    }
}

#[test]
fn profile_exposes_only_read_only_price_fields() {
    for (body, expected) in [
        ("post.recent_posts = 0 return 0", "readonly"),
        ("post.sender.level = 0 return 0", "readonly"),
        ("return post.sender.balance", "unknown post.sender.balance"),
        ("return post.recent_post", "did you mean post.recent_posts?"),
        ("return post.message", "unknown post.message"),
    ] {
        let error = formula(body)
            .post_price(context(1, 0), limits())
            .unwrap_err();
        assert!(error.message.contains(expected), "{error}");
        assert!(error.message.contains("post_price.luau:1"), "{error}");
    }

    let module = formula(
        "assert(classes == nil and MUna.on_command == nil and MUna.on_starter == nil and MUna.on_reset == nil) return 1",
    );
    assert_eq!(module.post_price(context(1, 0), limits()).unwrap(), 1);
    let late = formula("MUna.on_post_price(function() return 0 end) return 0");
    let error = late.post_price(context(1, 0), limits()).unwrap_err();
    assert!(error.message.contains("destructed"), "{error}");
}

#[test]
fn private_state_is_fresh_for_each_quotation_even_after_failure() {
    let module = compile(
        r#"
        local calls = 0
        MUna.on_post_price(function(post)
            calls += 1
            if post.sender.level == 1 then error("reject") end
            return calls * post.recent_posts
        end)
    "#,
    );
    assert_eq!(module.post_price(context(5, 3), limits()).unwrap(), 3);
    assert!(module.post_price(context(1, 6), limits()).is_err());
    assert_eq!(module.post_price(context(5, 9), limits()).unwrap(), 9);
    assert_eq!(module.post_price(context(5, 3), limits()).unwrap(), 3);
}

#[test]
fn load_and_callback_obey_limits() {
    let input = context(1, 0);
    let valid = formula("return 7");
    let expired = Limits {
        deadline: Instant::now(),
        ..limits()
    };
    assert!(
        valid
            .post_price(input, expired)
            .unwrap_err()
            .message
            .contains("time limit")
    );
    let tiny = Limits {
        memory_bytes: NonZeroUsize::new(1).unwrap(),
        ..limits()
    };
    assert!(
        valid
            .validate_post_price(tiny)
            .unwrap_err()
            .message
            .contains("memory budget")
    );

    let loop_at_load = compile("while true do end");
    let load_budget = Limits {
        deadline: Instant::now() + Duration::from_millis(150),
        ..limits()
    };
    assert!(
        loop_at_load
            .validate_post_price(load_budget)
            .unwrap_err()
            .message
            .contains("time limit")
    );

    let loop_at_call = formula("while true do end");
    loop_at_call.validate_post_price(limits()).unwrap();
    let call_budget = Limits {
        deadline: Instant::now() + Duration::from_millis(150),
        ..limits()
    };
    assert!(
        loop_at_call
            .post_price(input, call_budget)
            .unwrap_err()
            .message
            .contains("time limit")
    );

    let allocate = formula("local a = {} for i = 1, 1000000 do a[i] = {i} end return 0");
    assert!(
        allocate
            .post_price(input, limits())
            .unwrap_err()
            .message
            .contains("memory")
    );
    assert_eq!(valid.post_price(input, limits()).unwrap(), 7);
}
