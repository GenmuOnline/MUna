//! Per-world routing. The host checks permissions and quotas on the canonical
//! name before running a callback. Only owned decisions leave the VM.
use crate::{
    Limits, ListenerError, Module, Player, player,
    values::{method, plain, seal, text},
};
use mlua::{Error, Function, Lua, MultiValue, Result, Table, Value};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Instant,
};

const EVENT: &str = "on_command";

pub fn command_declarations(classes: &[&str]) -> String {
    player::declarations(classes, include_str!("commands.d.luau"))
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
}

/// Resolved request. Authorization and rate limits must use [Self::name].
pub struct CommandRequest<'a> {
    name: &'a str,
    arguments: &'a str,
    script: Option<&'a Script>,
    classes: &'a [String],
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

    /// The host must authorize the resolved name before this step. Native
    /// operations have their own validation even after an Allow decision.
    pub fn execute(
        self,
        player: Player<'_>,
        limits: Limits,
    ) -> std::result::Result<CommandDecision, ListenerError> {
        if Instant::now() >= limits.deadline {
            return Err(ListenerError {
                module: self
                    .script
                    .map_or("world", |script| &script.module.name)
                    .into(),
                event: "execute command",
                message: "execution time limit exceeded".into(),
            });
        }
        let Some(script) = self.script else {
            return Ok(CommandDecision::Allow);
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
                let player = player.lend(scope, &classes)?;
                decide(lua, &callback, player, self.name, self.arguments)
            })
    }
}

fn decide(
    lua: &Lua,
    callback: &Function,
    player: mlua::AnyUserData,
    name: &str,
    args: &str,
) -> Result<CommandDecision> {
    let pending = RefCell::new(None);
    let token = lua.create_table()?;
    token.set_readonly(true);
    lua.scope(|scope| {
        let cmd = lua.create_table()?;
        cmd.set("arguments", args)?;
        for action in ["reply", "deny", "allow"] {
            let pending = &pending;
            let token = &token;
            method(scope, &cmd, action, move |values| {
                let decision = match (action, values) {
                    ("reply", [v]) => CommandDecision::Reply(text(v, "reply")?),
                    ("deny", [v]) => CommandDecision::Deny(text(v, "reason")?),
                    ("allow", []) if name == "reset" => CommandDecision::Allow,
                    _ => return Err(Error::runtime(format!("invalid {action} for {name}"))),
                };
                if pending.replace(Some(decision)).is_some() {
                    return Err(Error::runtime("multiple decisions"));
                }
                Ok(token.clone())
            })?;
        }
        seal(lua, &cmd, "command")?;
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
