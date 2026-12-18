//! Per-world routing. The host uses the canonical name and resolved request
//! details to authorize and rate-limit commands. Only owned decisions leave the VM.
use crate::{
    GmContext, Limits, ListenerError, Module, Player, player,
    values::{method, number, plain, seal_with_optional, text},
};
use mlua::{
    Error, Function, Lua, MultiValue, Result, Table, UserData, UserDataFields, UserDataMethods,
    Value,
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Instant,
};

const EVENT: &str = "on_command";

/// The current-world permission required for an administrative move.
pub const MOVE_PERMISSION: &str = "player.move";

pub fn command_declarations(classes: &[&str]) -> String {
    player::declarations(classes, include_str!("commands.d.luau"))
}

/// Editor declarations for a module that filters the native move command.
pub fn move_command_declarations(classes: &[&str]) -> String {
    player::declarations(classes, include_str!("move.d.luau"))
}

/// Host-supplied names without a slash. An explicit empty list clears aliases.
#[derive(Default)]
pub struct CommandConfig<'a> {
    pub aliases: &'a [(&'a str, &'a [&'a str])],
    pub reserved: &'a [&'a str],
    pub disabled: &'a [&'a str],
}

#[derive(Debug, PartialEq, Eq)]
pub enum CommandDecision {
    /// Continue the native operation, subject to all host checks.
    Allow,
    Deny(String),
    Reply(String),
}

/// A move filter's decision. The host owns any movement or Zen change.
#[derive(Debug, PartialEq, Eq)]
pub enum MoveDecision {
    /// Continue the native operation with the proposed Zen cost.
    Allow {
        zen: u32,
    },
    Deny(String),
    Reply(String),
}

/// Host-resolved destination for one move invocation.
#[derive(Clone, Copy)]
pub struct MoveContext<'a> {
    /// Canonical target character name for staff moves, or `None` for travel.
    pub target: Option<&'a str>,
    pub destination: MoveDestination<'a>,
}

/// Canonical map name and cell coordinates already validated by the host.
#[derive(Clone, Copy)]
pub struct MoveDestination<'a> {
    pub map: &'a str,
    pub x: u16,
    pub y: u16,
}

impl UserData for MoveDestination<'_> {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("map", |lua, v| lua.create_string(v.map));
        fields.add_field_method_get("x", |_, v| Ok(v.x));
        fields.add_field_method_get("y", |_, v| Ok(v.y));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        player::reject_unknown(methods);
    }
}

type Routes = BTreeMap<String, (Arc<str>, Option<usize>)>;
type Handlers = BTreeMap<String, (Vec<String>, Function)>;
type Manifest = BTreeMap<String, Vec<String>>;
struct Script {
    module: Module,
    manifest: Manifest,
}
struct Route {
    module: Option<usize>,
    aliases: Vec<String>,
}

/// One immutable candidate. Replace only after successful preparation.
pub struct CommandRegistry {
    classes: Vec<String>,
    scripts: Vec<Script>,
    routes: Routes,
    native_move: bool,
}

/// Resolved request. Authorization and rate limits must use [Self::name].
pub struct CommandRequest<'a> {
    name: &'a str,
    arguments: &'a str,
    script: Option<&'a Script>,
    classes: &'a [String],
    native_move: bool,
}

fn normalize(name: &str) -> Result<String> {
    if name.is_empty()
        || name.contains('/')
        || name.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(Error::runtime(format!("invalid command name {name:?}")));
    }
    Ok(name.to_ascii_lowercase())
}

fn charge(budget: &mut usize, key: &str) -> Result<()> {
    *budget = budget
        .checked_sub(key.len())
        .ok_or_else(|| Error::runtime("command name budget exceeded"))?;
    Ok(())
}

fn aliases(opts: &Value, budget: &mut usize) -> Result<Vec<String>> {
    let t = plain(opts, "command options")?;
    t.for_each::<Value, Value>(|key, _| {
        if text(&key, "option")? != "aliases" {
            return Err(Error::runtime("expected only aliases"));
        }
        Ok(())
    })?;
    let v: Value = t.raw_get("aliases")?;
    let entries = plain(&v, "aliases")?;
    let mut count = 0;
    entries.for_each::<Value, Value>(|_, _| {
        count += 1;
        Ok(())
    })?;
    let mut result = Vec::new();
    for i in 1..=count {
        let s = text(&entries.raw_get(i)?, "alias")?;
        charge(budget, &s)?;
        result.push(normalize(&s)?);
    }
    Ok(result)
}

fn load(module: &Module, lua: &Lua, classes: &Table, mut budget: usize) -> Result<Handlers> {
    let mut handlers = Handlers::new();
    module.load_listeners(lua, EVENT, classes, |mut args: MultiValue| {
        let (key, aliases, handler) = match args.make_contiguous() {
            [key, Value::Function(f)] => (key, vec![], f),
            [key, opts, Value::Function(f)] => (key, aliases(opts, &mut budget)?, f),
            _ => {
                return Err(Error::runtime(
                    "expected on_command(name, [options,] function)",
                ));
            }
        };
        let name = normalize(&text(key, "command")?)?;
        charge(&mut budget, &name)?;
        if name == "post" || handlers.contains_key(&name) {
            return Err(Error::runtime(format!(
                "reserved or duplicate command {name}"
            )));
        }
        handlers.insert(name, (aliases, handler.clone()));
        Ok(())
    })?;
    if handlers.is_empty() {
        return Err(Error::runtime("expected MUna.on_command"));
    }
    Ok(handlers)
}

fn manifest(handlers: &Handlers) -> Manifest {
    handlers
        .iter()
        .map(|(key, (a, _))| (key.clone(), a.clone()))
        .collect()
}

fn config_error(msg: impl ToString) -> ListenerError {
    ListenerError {
        module: "world".into(),
        event: EVENT,
        message: msg.to_string(),
    }
}

impl CommandRegistry {
    /// Prepare a revision with owned class keys and shared compiled bytecode.
    pub fn prepare(
        modules: &[&Module],
        classes: &[&str],
        config: CommandConfig<'_>,
        limits: Limits,
    ) -> std::result::Result<Self, ListenerError> {
        Self::prepare_registry(modules, classes, config, limits, false)
    }

    /// Prepare a registry with an opt-in native `move` route and required filter.
    /// Resolve its aliases normally and invoke it with [CommandRequest::execute_move].
    pub fn prepare_with_move(
        modules: &[&Module],
        classes: &[&str],
        config: CommandConfig<'_>,
        limits: Limits,
    ) -> std::result::Result<Self, ListenerError> {
        Self::prepare_registry(modules, classes, config, limits, true)
    }

    fn prepare_registry(
        modules: &[&Module],
        classes: &[&str],
        config: CommandConfig<'_>,
        limits: Limits,
        native_move: bool,
    ) -> std::result::Result<Self, ListenerError> {
        limits.check().map_err(config_error)?;
        let mut scripts = Vec::new();
        let mut names = BTreeMap::new();
        for &module in modules {
            let definitions = module.evaluate(EVENT, classes, limits, |lua, _, classes| {
                load(module, lua, &classes, limits.memory_bytes.get()).map(|h| manifest(&h))
            })?;
            for (name, aliases) in &definitions {
                let route = Route {
                    module: Some(scripts.len()),
                    aliases: aliases.clone(),
                };
                if let Some(old) = names.insert(name.clone(), route) {
                    let old: &Script = &scripts[old.module.unwrap()];
                    return Err(config_error(format!(
                        "duplicate {name} in {} and {}",
                        old.module.name, module.name
                    )));
                }
            }
            scripts.push(Script {
                module: module.clone(),
                manifest: definitions,
            });
        }
        if native_move && !names.contains_key("move") {
            return Err(config_error(
                "native move requires a registered move filter",
            ));
        }
        for name in ["reset", "post"] {
            names.entry(name.into()).or_insert(Route {
                module: None,
                aliases: vec![],
            });
        }
        let routes = build_routes(names, config, &scripts).map_err(config_error)?;
        let classes = classes.iter().map(|key| (*key).to_owned()).collect();
        limits.check().map_err(config_error)?;
        Ok(Self {
            classes,
            scripts,
            routes,
            native_move,
        })
    }

    pub fn resolve<'r>(&'r self, line: &'r str) -> Option<CommandRequest<'r>> {
        let line = line.strip_prefix('/')?;
        let (token, args) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let (name, module) = self.routes.get(&token.to_ascii_lowercase())?;
        Some(CommandRequest {
            name,
            arguments: args.trim(),
            script: module.map(|idx| &self.scripts[idx]),
            classes: &self.classes,
            native_move: self.native_move && name.as_ref() == "move",
        })
    }
}

fn build_routes(
    mut names: BTreeMap<String, Route>,
    config: CommandConfig<'_>,
    scripts: &[Script],
) -> Result<Routes> {
    let normalized = |keys: &[&str]| {
        keys.iter()
            .map(|s| normalize(s))
            .collect::<Result<BTreeSet<_>>>()
    };
    let reserved = normalized(config.reserved)?;
    let disabled = normalized(config.disabled)?;
    if let Some(missing) = disabled.iter().find(|name| !names.contains_key(*name)) {
        return Err(Error::runtime(format!(
            "unknown disabled command {missing}"
        )));
    }
    let mut overridden = BTreeSet::new();
    for &(name, aliases) in config.aliases {
        let key = normalize(name)?;
        let route = names
            .get_mut(&key)
            .ok_or_else(|| Error::runtime(format!("unknown command {name}")))?;
        if !overridden.insert(key) {
            return Err(Error::runtime(format!("duplicate settings for {name}")));
        }
        route.aliases = aliases
            .iter()
            .map(|a| normalize(a))
            .collect::<Result<_>>()?;
    }
    let mut routes = Routes::new();
    let mut sources = BTreeMap::new();
    for (name, route) in &names {
        let canonical = Arc::<str>::from(name.as_str());
        let source = route
            .module
            .map_or("native", |id| scripts[id].module.name.as_str());
        for (index, key) in std::iter::once(name).chain(&route.aliases).enumerate() {
            let origin = if index > 0 && overridden.contains(name) {
                "world"
            } else {
                source
            };
            let location = (origin, name, index);
            if reserved.contains(key) {
                return Err(Error::runtime(format!(
                    "reserved {key} in {origin}/{name}[{index}]"
                )));
            }
            if let Some((other, cmd, pos)) = sources.insert(key, location) {
                return Err(Error::runtime(format!(
                    "duplicate {key} in {other}/{cmd}[{pos}] and {origin}/{name}[{index}]"
                )));
            }
            if !disabled.contains(name) {
                routes.insert(key.clone(), (Arc::clone(&canonical), route.module));
            }
        }
    }
    Ok(routes)
}

impl CommandRequest<'_> {
    pub fn name(&self) -> &str {
        self.name
    }
    pub fn arguments(&self) -> &str {
        self.arguments
    }

    /// Whether the resolved route has a Luau filter in this revision.
    pub fn has_filter(&self) -> bool {
        self.script.is_some()
    }

    /// The host must authorize the resolved name before this step. Native
    /// operations have their own validation even after an Allow decision.
    pub fn execute(
        self,
        player: Player<'_>,
        limits: Limits,
    ) -> std::result::Result<CommandDecision, ListenerError> {
        self.execute_with_context(player, limits, None)
            .map(|decision| match decision {
                MoveDecision::Allow { .. } => CommandDecision::Allow,
                MoveDecision::Deny(reason) => CommandDecision::Deny(reason),
                MoveDecision::Reply(message) => CommandDecision::Reply(message),
            })
    }

    /// Evaluate a native move with the actor's current-world GM state and the
    /// resolved movement details. The host must authorize the request and validate
    /// its canonical destination before the call, then recheck both before applying it.
    pub fn execute_move(
        self,
        player: Player<'_>,
        gm: GmContext<'_>,
        movement: MoveContext<'_>,
        limits: Limits,
    ) -> std::result::Result<MoveDecision, ListenerError> {
        self.execute_with_context(player, limits, Some((gm, movement)))
    }

    fn execute_with_context(
        self,
        player: Player<'_>,
        limits: Limits,
        context: Option<(GmContext<'_>, MoveContext<'_>)>,
    ) -> std::result::Result<MoveDecision, ListenerError> {
        let execution_error = |message: &str| ListenerError {
            module: self
                .script
                .map_or("world", |script| &script.module.name)
                .into(),
            event: "execute command",
            message: message.into(),
        };
        if Instant::now() >= limits.deadline {
            return Err(execution_error("execution time limit exceeded"));
        }
        match (self.native_move, context.is_some()) {
            (true, false) => return Err(execution_error("native move requires a move context")),
            (false, true) => return Err(execution_error("expected a native move route")),
            _ => {}
        }
        if let Some((gm, movement)) = context
            && movement.target.is_some()
            && !(gm.gm_active && gm.permission(MOVE_PERMISSION) == Some(true))
        {
            return Err(execution_error(
                "administrative move requires GM mode and player.move",
            ));
        }
        let Some(script) = self.script else {
            return Ok(MoveDecision::Allow { zen: 0 });
        };
        script
            .module
            .evaluate(EVENT, self.classes, limits, |lua, scope, classes| {
                let mut handlers = load(&script.module, lua, &classes, limits.memory_bytes.get())?;
                if manifest(&handlers) != script.manifest {
                    return Err(Error::runtime("command registrations changed"));
                }
                let (_, callback) = handlers
                    .remove(self.name)
                    .ok_or_else(|| Error::runtime("missing callback"))?;
                let (player, movement) = match context {
                    Some((gm, movement)) => {
                        (player.lend_with_gm(scope, &classes, gm)?, Some(movement))
                    }
                    None => (player.lend(scope, &classes)?, None),
                };
                decide(lua, &callback, player, self.name, self.arguments, movement)
            })
    }
}

fn decide(
    lua: &Lua,
    callback: &Function,
    player: mlua::AnyUserData,
    name: &str,
    args: &str,
    movement: Option<MoveContext<'_>>,
) -> Result<MoveDecision> {
    let pending = RefCell::new(None);
    let token = lua.create_table()?;
    token.set_readonly(true);
    lua.scope(|scope| {
        let cmd = lua.create_table()?;
        cmd.set("arguments", args)?;
        if let Some(movement) = movement {
            cmd.set("target", movement.target)?;
            cmd.set("destination", scope.create_userdata(movement.destination)?)?;
        }
        for action in ["reply", "deny", "allow"]
            .into_iter()
            .chain(movement.map(|_| "allow_with_zen_cost"))
        {
            let pending = &pending;
            let token = &token;
            method(scope, &cmd, action, move |values| {
                let decision = match (action, values) {
                    ("reply", [v]) => MoveDecision::Reply(text(v, "reply")?),
                    ("deny", [v]) => MoveDecision::Deny(text(v, "reason")?),
                    ("allow", []) if name == "reset" || movement.is_some() => {
                        MoveDecision::Allow { zen: 0 }
                    }
                    ("allow_with_zen_cost", _) if movement.is_some_and(|m| m.target.is_some()) => {
                        return Err(Error::runtime("allow_with_zen_cost requires self-travel"));
                    }
                    ("allow_with_zen_cost", [v]) => MoveDecision::Allow {
                        zen: number(v, "Zen cost")?,
                    },
                    _ => return Err(Error::runtime(format!("invalid {action} for {name}"))),
                };
                if pending.replace(Some(decision)).is_some() {
                    return Err(Error::runtime("multiple decisions"));
                }
                Ok(token.clone())
            })?;
        }
        seal_with_optional(lua, &cmd, "command", movement.map(|_| "target"))?;
        let mut result: MultiValue = callback.call((player, cmd))?;
        if !matches!(result.make_contiguous(),[Value::Table(t)] if *t==token) {
            return Err(Error::runtime(
                "return exactly one decision from this command",
            ));
        }
        Ok(())
    })?;
    pending
        .into_inner()
        .ok_or_else(|| Error::runtime("missing command decision"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Character, Stats};

    #[test]
    fn move_views_and_methods_expire_when_callback_returns() -> Result<()> {
        let lua = Lua::new();
        let character = Character {
            name: "Aster".into(),
            class: "dark_lord".into(),
            level: 20,
            zen: 0,
            resets: 0,
            vip: 0,
            unspent_points: 0,
            stats: Stats {
                strength: 0,
                agility: 0,
                vitality: 0,
                energy: 0,
                command: None,
            },
        };
        for (outcome, succeeds) in [
            ("return c:allow()", true),
            ("error('failed policy')", false),
        ] {
            lua.scope(|scope| {
                let classes = crate::catalog::classes(&lua, scope, &["dark_lord"])?;
                let player = Player { character: &character, world: 3 }.lend_with_gm(
                    scope,
                    &classes,
                    GmContext { gm_active: true, permissions: &[(MOVE_PERMISSION, true)] },
                )?;
                let callback: Function = lua.load(format!(
                    "return function(p,c)
                        saved_player, saved_method, saved_destination = p, p.has_permission, c.destination
                        assert(saved_method(saved_player, 'player.move') and saved_destination.x == 125)
                        {outcome}
                    end"
                )).eval()?;
                let context = MoveContext {
                    target: None,
                    destination: MoveDestination { map: "lorencia", x: 125, y: 130 },
                };
                assert_eq!(decide(&lua, &callback, player, "move", "lorencia", Some(context)).is_ok(), succeeds);
                assert!(lua.load("return saved_destination.x").eval::<Value>().is_err());
                Ok(())
            })?;
            for read in [
                "saved_player.gm_active",
                "saved_method(saved_player, 'player.move')",
            ] {
                assert!(
                    lua.load(format!("return {read}")).eval::<Value>().is_err(),
                    "{read}"
                );
            }
        }
        Ok(())
    }
}
