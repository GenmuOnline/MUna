use muna::{
    ChatChannel, ChatPresentation, ChatProfile, ChatSender, Limits, Module, chat_declarations,
};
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

fn profile() -> ChatProfile {
    ChatProfile::new(&[
        (ChatChannel::Public, &["Default"]),
        (ChatChannel::Whisper, &["Default", "Cyan"]),
    ])
    .unwrap()
}

fn sender(gm_active: bool) -> ChatSender<'static> {
    ChatSender {
        name: "Aster",
        world: 1,
        gm_active,
    }
}

fn module(source: &str) -> Module {
    Module::compile("chat.luau", source, limits().deadline).unwrap()
}

#[test]
fn presentation_is_scoped_to_the_channel_and_host_sender() {
    let active = module(include_str!("../examples/chat.luau"))
        .prepare_chat(profile(), "Aster", 1, limits())
        .unwrap();
    for gm_active in [false, true] {
        let presentation = active
            .present(ChatChannel::Whisper, sender(gm_active), limits())
            .unwrap();
        assert_eq!(
            presentation.color.as_ref().map(|color| color.name()),
            Some("Cyan")
        );
        assert!(presentation.show_world);
        assert_eq!(presentation.show_gm_badge, gm_active);
    }
    assert_eq!(
        active
            .present(ChatChannel::Public, sender(false), limits())
            .unwrap(),
        ChatPresentation::default()
    );
}

#[test]
fn removing_supported_color_rejects_candidate_and_preserves_active_profile() {
    let source = module(include_str!("../examples/chat.luau"));
    let active = source
        .prepare_chat(profile(), "Aster", 1, limits())
        .unwrap();
    let default_only = ChatProfile::new(&[(ChatChannel::Whisper, &["Default"])]).unwrap();
    let declarations = chat_declarations(&default_only);
    assert!(declarations.contains("read Default: ChatColor"));
    assert!(declarations.contains("read Whisper: ChatChannel"));
    assert!(!declarations.contains("Cyan"));
    assert!(!declarations.contains("Public"));
    let error = source
        .prepare_chat(default_only, "Aster", 1, limits())
        .err()
        .unwrap();
    assert!(error.message.contains("unknown Chat.Color.Cyan"), "{error}");
    assert_eq!(
        active
            .present(ChatChannel::Whisper, sender(false), limits())
            .unwrap()
            .color
            .unwrap()
            .name(),
        "Cyan"
    );
}

#[test]
fn defaults_cover_omitted_selection_and_explicit_default() {
    let active = module(
        r#"
        MUna.on_chat(Chat.Channel.Public, function(message)
            assert(message.sender.name == "Aster")
            assert(message.sender.world == 1)
        end)
        MUna.on_chat(Chat.Channel.Whisper, function(message)
            message:set_color(Chat.Color.Cyan)
            message:set_color(Chat.Color.Default)
        end)
    "#,
    )
    .prepare_chat(profile(), "Aster", 1, limits())
    .unwrap();
    for channel in [ChatChannel::Public, ChatChannel::Whisper] {
        assert_eq!(
            active.present(channel, sender(true), limits()).unwrap(),
            ChatPresentation::default()
        );
    }
    let error = active
        .present(ChatChannel::Party, sender(true), limits())
        .unwrap_err();
    assert!(
        error.message.starts_with("Party:") && error.message.contains("unsupported chat channel"),
        "{error}"
    );
}

#[test]
fn invalid_capabilities_and_registrations_reject_candidate() {
    for (channels, diagnostic) in [
        (
            &[(ChatChannel::Whisper, &["Cyan"][..])][..],
            "missing chat color Default",
        ),
        (
            &[(ChatChannel::Whisper, &["Default", "Default"][..])][..],
            "duplicate chat color",
        ),
        (
            &[(ChatChannel::Whisper, &["Default", "end"][..])][..],
            "invalid chat color",
        ),
        (
            &[(ChatChannel::Whisper, &["Default", "bright cyan"][..])][..],
            "invalid chat color",
        ),
        (
            &[(ChatChannel::Public, &["Default"][..]); 2][..],
            "duplicate chat channel",
        ),
    ] {
        let error = ChatProfile::new(channels).err().unwrap();
        assert!(error.to_string().contains(diagnostic), "{error}");
    }
    for (source, diagnostic) in [
        (
            r#"
            MUna.on_chat(Chat.Channel.Whisper, function() end)
            MUna.on_chat(Chat.Channel.Whisper, function() end)
        "#,
            "duplicate MUna.on_chat registration for Whisper",
        ),
        (
            "MUna.on_chat(Chat.Channel.Whsiper, function() end)",
            "did you mean Chat.Channel.Whisper",
        ),
        (
            "MUna.on_chat(Chat.Channel.Party, function() end)",
            "unknown Chat.Channel.Party",
        ),
        (
            r#"MUna.on_chat("Whisper", function() end)"#,
            "expects a Chat.Channel and a function",
        ),
        (
            "MUna.on_chat(Chat.Channel.Whisper, function() end, nil)",
            "expects a Chat.Channel and a function",
        ),
        (
            "MUna.on_chat(Chat.Color.Cyan, function() end)",
            "expects a Chat.Channel and a function",
        ),
        ("Chat.Color.Cyan = Chat.Color.Default", "readonly"),
        ("return nil", "listener modules must not return values"),
    ] {
        let error = module(source)
            .prepare_chat(profile(), "Aster", 1, limits())
            .err()
            .unwrap();
        assert_eq!(error.event, "on_chat");
        assert_eq!(error.module, "chat.luau");
        assert!(error.message.contains(diagnostic), "{source}\n{error}");
    }
}

#[test]
fn callback_attempts_fail_atomically_and_leave_next_call_isolated() {
    for (attempt, diagnostic) in [
        (
            "message:set_color(Chat.Color.Cayn)",
            "did you mean Chat.Color.Cyan",
        ),
        (
            r#"message:set_color("Cyan")"#,
            "expects exactly one Chat.Color",
        ),
        ("message:set_color(7)", "expects exactly one Chat.Color"),
        ("message:set_color({})", "expects exactly one Chat.Color"),
        (
            "message:set_color(Chat.Channel.Public)",
            "expects exactly one Chat.Color",
        ),
        (
            "message:set_color(Chat.Color.Default, nil)",
            "expects exactly one Chat.Color",
        ),
        ("message.show_world({})", "invalid receiver"),
        ("message:show_world(nil)", "expects no arguments"),
        ("message:show_gm_badge(nil)", "expects no arguments"),
        ("message:show_gm_badge()", "requires an active GM sender"),
        ("local _ = message.text", "unknown message.text"),
        ("local _ = message.recipient", "unknown message.recipient"),
        ("local _ = message.members", "unknown message.members"),
        ("local _ = message.sender.level", "unknown property"),
        ("message.sender.gm_active = true", "gm_active"),
        ("message.sender = {}", "readonly"),
        (
            "MUna.on_chat(Chat.Channel.Public, function() end)",
            "destructed",
        ),
        ("return nil", "chat callbacks must not return values"),
    ] {
        let source = format!(
            r#"
            local previous
            MUna.on_chat(Chat.Channel.Whisper, function(message)
                assert(previous == nil)
                previous = message
                if message.sender.name == "Rejected" then
                    message:set_color(Chat.Color.Cyan)
                    message:show_world()
                    {attempt}
                end
            end)
        "#
        );
        let active = module(&source)
            .prepare_chat(profile(), "Aster", 1, limits())
            .unwrap();
        let rejected = ChatSender {
            name: "Rejected",
            ..sender(false)
        };
        let error = active
            .present(ChatChannel::Whisper, rejected, limits())
            .unwrap_err();
        assert!(error.message.contains(diagnostic), "{attempt}\n{error}");
        assert_eq!(
            active
                .present(ChatChannel::Whisper, sender(false), limits())
                .unwrap(),
            ChatPresentation::default()
        );
    }
}

#[test]
fn incompatible_channel_and_gm_branch_fail_during_preparation() {
    for (body, diagnostic) in [
        (
            "message:set_color(Chat.Color.Cyan)",
            "chat color Cyan is unavailable for Public",
        ),
        (
            r#"if message.sender.gm_active then error("active GM fixture reached") end"#,
            "active GM fixture reached",
        ),
    ] {
        let source = format!("MUna.on_chat(Chat.Channel.Public, function(message) {body} end)");
        let error = module(&source)
            .prepare_chat(profile(), "Aster", 1, limits())
            .err()
            .unwrap();
        assert!(error.message.contains(diagnostic), "{error}");
    }
}

#[test]
fn load_and_callback_deadlines_discard_proposals() {
    let brief = || Limits {
        deadline: Instant::now() + Duration::from_millis(100),
        ..limits()
    };
    let loading = module("while true do end");
    let error = loading
        .prepare_chat(profile(), "Aster", 1, brief())
        .err()
        .unwrap();
    assert!(error.message.contains("time limit exceeded"), "{error}");

    let active = module(
        r#"
        MUna.on_chat(Chat.Channel.Whisper, function(message)
            if message.sender.name == "Late" then
                message:set_color(Chat.Color.Cyan)
                while true do end
            end
        end)
    "#,
    )
    .prepare_chat(profile(), "Aster", 1, limits())
    .unwrap();
    let late = ChatSender {
        name: "Late",
        ..sender(false)
    };
    let error = active
        .present(ChatChannel::Whisper, late, brief())
        .unwrap_err();
    assert!(error.message.contains("time limit exceeded"), "{error}");
    assert_eq!(
        active
            .present(ChatChannel::Whisper, sender(false), limits())
            .unwrap(),
        ChatPresentation::default()
    );
    let expired = Limits {
        deadline: Instant::now(),
        ..limits()
    };
    let error = active
        .present(ChatChannel::Public, sender(false), expired)
        .unwrap_err();
    assert!(error.message.contains("time limit exceeded"), "{error}");
}
