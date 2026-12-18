//! Presentation proposals for messages already authorized by the host.
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use mlua::{
    Error, Function, Lua, MultiValue, Result, Scope, Table, UserData, UserDataFields,
    UserDataMethods, Value,
};

use crate::{
    Limits, ListenerError, Module, player, starter,
    values::{method, seal},
};

const EVENT: &str = "on_chat";
const DEFAULT: &str = "Default";
const EXPECTED_CHANNEL: &str = "MUna.on_chat expects a Chat.Channel and a function";
const EXPECTED_COLOR: &str = "set_color expects exactly one Chat.Color";

/// A presentation channel. The host enables channels explicitly in [ChatProfile].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChatChannel {
    Public,
    Whisper,
    Party,
    Guild,
    Alliance,
    Post,
    Trade,
}

impl ChatChannel {
    fn name(self) -> &'static str {
        match self {
            Self::Public => "Public",
            Self::Whisper => "Whisper",
            Self::Party => "Party",
            Self::Guild => "Guild",
            Self::Alliance => "Alliance",
            Self::Post => "Post",
            Self::Trade => "Trade",
        }
    }
}

impl UserData for ChatChannel {}

/// A named style from the generation's palette.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChatColor(String);

impl ChatColor {
    /// Palette key the host resolves to a style supported by the receiver.
    pub fn name(&self) -> &str {
        &self.0
    }
}

impl UserData for ChatColor {}

/// A malformed host capability list.
#[derive(Debug)]
pub struct ChatProfileError(String);

impl fmt::Display for ChatProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ChatProfileError {}

/// World capabilities already filtered by the host's generation and protocol.
pub struct ChatProfile(BTreeMap<ChatChannel, BTreeSet<ChatColor>>);

impl ChatProfile {
    /// Each enabled channel must appear once and include `Default` for its native style.
    /// Palette keys must be unique within the channel and valid Luau identifiers.
    pub fn new(channels: &[(ChatChannel, &[&str])]) -> std::result::Result<Self, ChatProfileError> {
        let mut profile = BTreeMap::new();
        for &(channel, names) in channels {
            if profile.contains_key(&channel) {
                return Err(ChatProfileError(format!(
                    "duplicate chat channel {}",
                    channel.name()
                )));
            }
            let mut styles = BTreeSet::new();
            for &name in names {
                if !starter::identifier(name) {
                    return Err(ChatProfileError(format!(
                        "invalid chat color {name:?} for {}",
                        channel.name()
                    )));
                }
                if !styles.insert(ChatColor(name.to_owned())) {
                    return Err(ChatProfileError(format!(
                        "duplicate chat color {name:?} for {}",
                        channel.name()
                    )));
                }
            }
            if !names.contains(&DEFAULT) {
                return Err(ChatProfileError(format!(
                    "missing chat color Default for {}",
                    channel.name()
                )));
            }
            profile.insert(channel, styles);
        }
        Ok(Self(profile))
    }

    fn colors(&self) -> BTreeSet<&ChatColor> {
        self.0.values().flatten().collect()
    }

    fn namespace<'s, 'a>(&'a self, lua: &Lua, scope: &'s Scope<'s, 'a>) -> Result<Table> {
        let channels = lua.create_table()?;
        for channel in self.0.keys() {
            channels.set(channel.name(), scope.create_userdata_ref(channel)?)?;
        }
        seal(lua, &channels, "Chat.Channel")?;

        let colors = lua.create_table()?;
        for color in self.colors() {
            colors.set(color.name(), scope.create_userdata_ref(color)?)?;
        }
        seal(lua, &colors, "Chat.Color")?;

        let chat = lua.create_table()?;
        chat.set("Channel", channels)?;
        chat.set("Color", colors)?;
        seal(lua, &chat, "Chat")?;
        Ok(chat)
    }
}

/// Generate editor declarations from the same profile the runtime consumes.
pub fn chat_declarations(profile: &ChatProfile) -> String {
    let mut output = include_str!("chat.d.luau").to_owned();
    let channels: Vec<_> = profile.0.keys().map(|channel| channel.name()).collect();
    starter::catalog(&mut output, "ChatChannels", &channels, "ChatChannel");
    let colors: Vec<_> = profile.colors().into_iter().map(ChatColor::name).collect();
    starter::catalog(&mut output, "ChatColors", &colors, "ChatColor");
    output.push_str("\ndeclare Chat: { read Channel: ChatChannels, read Color: ChatColors }\n");
    output
}

/// Identity read from the current sender session of an authorized message.
#[derive(Clone, Copy)]
pub struct ChatSender<'a> {
    pub name: &'a str,
    pub world: u16,
    /// True only with the required permission in this world and GM mode enabled.
    pub gm_active: bool,
}

impl UserData for ChatSender<'_> {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("name", |lua, sender| lua.create_string(sender.name));
        fields.add_field_method_get("world", |_, sender| Ok(sender.world));
        fields.add_field_method_get("gm_active", |_, sender| Ok(sender.gm_active));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        player::reject_unknown(methods);
    }
}

/// Visual changes that the host may apply to an already authorized message.
/// The default value keeps its original presentation.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ChatPresentation {
    /// `None` keeps the native color of the channel.
    pub color: Option<ChatColor>,
    pub show_world: bool,
    pub show_gm_badge: bool,
}

/// A validated module and its immutable world capabilities, ready for host publication.
pub struct PreparedChat {
    module: Module,
    profile: ChatProfile,
    channels: BTreeSet<ChatChannel>,
}

impl Module {
    /// Load the candidate and exercise each registered channel with the given fixture
    /// identity in both GM states. All checks share the supplied absolute deadline.
    ///
    /// The host can exercise additional identities with [PreparedChat::present] before
    /// publication. Failure leaves any revision already published by the host intact.
    pub fn prepare_chat(
        &self,
        profile: ChatProfile,
        representative_name: &str,
        representative_world: u16,
        limits: Limits,
    ) -> std::result::Result<PreparedChat, ListenerError> {
        let channels = self.evaluate_profile(EVENT, limits, |lua| {
            lua.scope(|scope| Ok(load(self, &profile, lua, scope)?.into_keys().collect()))
        })?;
        let candidate = PreparedChat {
            module: self.clone(),
            profile,
            channels,
        };
        for &channel in &candidate.channels {
            for gm_active in [false, true] {
                candidate.present(
                    channel,
                    ChatSender {
                        name: representative_name,
                        world: representative_world,
                        gm_active,
                    },
                    limits,
                )?;
            }
        }
        Ok(candidate)
    }
}

impl PreparedChat {
    /// Evaluate the selected channel with a fresh VM. A supported channel without a
    /// hook returns the native presentation. On error no proposal escapes, so the
    /// host keeps the authorized message's original presentation. Before rendering
    /// a badge the host must recheck current-world permission and GM mode.
    pub fn present(
        &self,
        channel: ChatChannel,
        sender: ChatSender<'_>,
        limits: Limits,
    ) -> std::result::Result<ChatPresentation, ListenerError> {
        let result = if !self.channels.contains(&channel) {
            limits
                .check()
                .and_then(|()| {
                    if self.profile.0.contains_key(&channel) {
                        Ok(ChatPresentation::default())
                    } else {
                        Err(Error::runtime("unsupported chat channel"))
                    }
                })
                .map_err(|error| ListenerError {
                    module: self.module.name.clone(),
                    event: EVENT,
                    message: error.to_string(),
                })
        } else {
            self.module.evaluate_profile(EVENT, limits, |lua| {
                lua.scope(|scope| {
                    let mut handlers = load(&self.module, &self.profile, lua, scope)?;
                    if !handlers.keys().eq(self.channels.iter()) {
                        return Err(Error::runtime("chat registrations changed"));
                    }
                    let callback = handlers
                        .remove(&channel)
                        .ok_or_else(|| Error::runtime("missing chat callback"))?;
                    present(
                        lua,
                        scope,
                        &callback,
                        sender,
                        &self.profile.0[&channel],
                        channel,
                    )
                })
            })
        };
        result.map_err(|mut error| {
            error.message = format!("{}: {}", channel.name(), error.message);
            error
        })
    }
}

fn load<'s, 'a>(
    module: &Module,
    profile: &'a ChatProfile,
    lua: &Lua,
    scope: &'s Scope<'s, 'a>,
) -> Result<BTreeMap<ChatChannel, Function>> {
    let mut handlers = BTreeMap::new();
    module.load_profile(
        lua,
        EVENT,
        Some(("Chat", profile.namespace(lua, scope)?)),
        |mut arguments| {
            let [Value::UserData(channel), Value::Function(callback)] = arguments.make_contiguous()
            else {
                return Err(Error::runtime(EXPECTED_CHANNEL));
            };
            let channel = channel
                .borrow_scoped::<ChatChannel, _>(|value| *value)
                .map_err(|error| expected_token(error, EXPECTED_CHANNEL))?;
            if handlers.insert(channel, callback.clone()).is_some() {
                return Err(Error::runtime(format!(
                    "duplicate MUna.on_chat registration for {}",
                    channel.name()
                )));
            }
            Ok(())
        },
    )?;
    Ok(handlers)
}

fn present<'s, 'a>(
    lua: &Lua,
    scope: &'s Scope<'s, 'a>,
    callback: &Function,
    sender: ChatSender<'a>,
    colors: &BTreeSet<ChatColor>,
    channel: ChatChannel,
) -> Result<ChatPresentation> {
    let pending = RefCell::new(ChatPresentation::default());
    lua.scope(|call| {
        let message = lua.create_table()?;
        message.set("sender", scope.create_userdata(sender)?)?;
        method(call, &message, "set_color", |args| {
            let [Value::UserData(color)] = args else {
                return Err(Error::runtime(EXPECTED_COLOR));
            };
            color
                .borrow_scoped::<ChatColor, _>(|color| {
                    if !colors.contains(color) {
                        return Err(Error::runtime(format!(
                            "chat color {} is unavailable for {}",
                            color.name(),
                            channel.name()
                        )));
                    }
                    pending.borrow_mut().color = (color.name() != DEFAULT).then(|| color.clone());
                    Ok(())
                })
                .map_err(|error| expected_token(error, EXPECTED_COLOR))?
        })?;
        method(call, &message, "show_world", |args| {
            no_args(args, "show_world")?;
            pending.borrow_mut().show_world = true;
            Ok(())
        })?;
        method(call, &message, "show_gm_badge", |args| {
            no_args(args, "show_gm_badge")?;
            if !sender.gm_active {
                return Err(Error::runtime("show_gm_badge requires an active GM sender"));
            }
            pending.borrow_mut().show_gm_badge = true;
            Ok(())
        })?;
        seal(lua, &message, "message")?;
        let returned: MultiValue = callback.call(message)?;
        if !returned.is_empty() {
            return Err(Error::runtime("chat callbacks must not return values"));
        }
        Ok(())
    })?;
    Ok(pending.into_inner())
}

fn expected_token(error: Error, message: &str) -> Error {
    match error {
        Error::UserDataTypeMismatch => Error::runtime(message),
        other => other,
    }
}

fn no_args(args: &[Value], name: &str) -> Result<()> {
    if !args.is_empty() {
        return Err(Error::runtime(format!("{name} expects no arguments")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_tokens_expire_with_their_scope() {
        let profile = ChatProfile::new(&[(ChatChannel::Whisper, &["Default"])]).unwrap();
        let lua = Lua::new();
        let token = lua
            .scope(|scope| {
                let colors: Table = profile.namespace(&lua, scope)?.get("Color")?;
                let token: mlua::AnyUserData = colors.get("Default")?;
                assert_eq!(
                    token.borrow_scoped::<ChatColor, _>(|color| color.name().to_owned())?,
                    DEFAULT
                );
                Ok(token)
            })
            .unwrap();
        assert!(token.borrow_scoped::<ChatColor, _>(|_| ()).is_err());
    }
}
