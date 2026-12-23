use std::{cell::Cell, fmt, num::NonZeroUsize, sync::Arc, time::Instant};

use mlua::{
    Function, Lua, LuaOptions, MultiValue, Scope, StdLib, Table, Value, VmState,
    chunk::{ChunkMode, Compiler},
};

use crate::StarterArgs;

/// Stage of an evaluation that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Turning text into private bytecode.
    Compile,
    /// Creating the VM and registering the module's hook.
    Load,
    /// Lending host values and invoking the registered function.
    Starter,
}

/// An owned diagnostic which does not keep the VM or the host views alive.
#[derive(Debug)]
pub struct Error {
    /// The source name supplied to [Module::compile].
    pub module: String,
    /// Stage that rejected the candidate.
    pub phase: Phase,
    /// Luau or adapter diagnostic, including the source line when available.
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let phase = match self.phase {
            Phase::Compile => "compile",
            Phase::Load => "load",
            Phase::Starter => "starter",
        };
        write!(f, "{} ({phase}): {}", self.module, self.message)
    }
}
impl std::error::Error for Error {}

/// Compiled Luau source with shared bytecode. No mutable script state survives
/// a call to [Self::run].
#[derive(Clone)]
pub struct Module {
    pub(crate) name: String,
    code: Arc<[u8]>,
}

impl Module {
    /// Compile trusted-size source text against the host's absolute preparation deadline.
    pub fn compile(name: &str, source: &str, deadline: Instant) -> Result<Self, Error> {
        let code = stage(name, Phase::Compile, deadline, || {
            if name.is_empty() || name.contains('\0') {
                return Err(mlua::Error::runtime(
                    "a nonempty source name without NUL is required",
                ));
            }
            // Luau treats a raw NUL as end of input and would accept just the prefix.
            if let Some((prefix, _)) = source.split_once('\0') {
                let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
                return Err(mlua::Error::runtime(format!(
                    "{name}:{line}: NUL in source"
                )));
            }
            Compiler::new().compile(source).map(Arc::from)
        })?;
        Ok(Self {
            name: name.to_owned(),
            code,
        })
    }

    /// Run the module for a single class. Discard pending host requests on any error.
    ///
    /// The adapter runs only after successful registration. It must lend read-only
    /// catalog members and keep its pending requests private until validation.
    pub fn run<'env>(
        &self,
        memory_bytes: NonZeroUsize,
        deadline: Instant,
        bind: impl for<'s> FnOnce(&Lua, &'s Scope<'s, 'env>) -> mlua::Result<StarterArgs>,
    ) -> Result<(), Error> {
        let (lua, hook) = stage(&self.name, Phase::Load, deadline, || {
            let lua = state(memory_bytes, deadline)?;
            let hook = self.register(&lua)?;
            Ok((lua, hook))
        })?;
        stage(&self.name, Phase::Starter, deadline, || {
            lua.scope(|scope| {
                let StarterArgs {
                    kit,
                    items,
                    classes,
                } = bind(&lua, scope)?;
                check_time(deadline)?;
                for table in [&kit, &items, &classes] {
                    table.set_readonly(true);
                }
                no_values(hook.call((kit, items, classes))?)
            })
        })
    }

    fn register(&self, lua: &Lua) -> mlua::Result<Function> {
        let env = environment(
            lua,
            "on_starter",
            lua.create_function(register_starter)?,
            None,
        )?;
        let result = lua
            .load(self.code.as_ref())
            .set_name(format!("@{}", self.name))
            .set_mode(ChunkMode::Binary)
            .set_environment(env)
            .call(())?;
        no_values(result)?;
        lua.named_registry_value::<Option<Function>>(HOOK)?
            .ok_or_else(|| mlua::Error::runtime("expected one MUna.on_starter function"))
    }
}

fn stage<T>(
    name: &str,
    phase: Phase,
    deadline: Instant,
    work: impl FnOnce() -> mlua::Result<T>,
) -> Result<T, Error> {
    let report = |err: mlua::Error| Error {
        module: name.to_owned(),
        phase,
        message: match err {
            // The standalone compiler reports a line without the source name.
            mlua::Error::SyntaxError { message, .. } => format!("{name}:{message}"),
            other => other.to_string(),
        },
    };
    check_time(deadline).map_err(report)?;
    let mut result = work().map_err(report);
    if let Err(timeout) = check_time(deadline) {
        let Err(original) = &mut result else {
            return Err(report(timeout));
        };
        if !original.message.contains(TIME_LIMIT) {
            original.message.push('\n');
            original.message.push_str(TIME_LIMIT);
        }
    }
    result
}

const TIME_LIMIT: &str = "time limit exceeded";

fn check_time(deadline: Instant) -> mlua::Result<()> {
    if Instant::now() >= deadline {
        return Err(mlua::Error::runtime(TIME_LIMIT));
    }
    Ok(())
}

fn state(memory_bytes: NonZeroUsize, deadline: Instant) -> mlua::Result<Lua> {
    let lua = Lua::new_with(StdLib::NONE, LuaOptions::default())?;
    if lua.used_memory() >= memory_bytes.get() {
        return Err(mlua::Error::runtime(
            "memory budget is too small for a Luau state",
        ));
    }
    lua.set_memory_limit(memory_bytes.get())?;
    lua.set_interrupt(move |_| {
        check_time(deadline)?;
        Ok(VmState::Continue)
    });
    lua.sandbox(true)?;
    Ok(lua)
}

const HOOK: &str = "muna.starter";

fn environment(
    lua: &Lua,
    event: &str,
    register: Function,
    capability: Option<(&str, Table)>,
) -> mlua::Result<Table> {
    let env = lua.create_table()?;
    let api = lua.create_table()?;
    api.set(event, register)?;
    if let Some((name, value)) = capability {
        env.set(name, value)?;
    }
    api.set_readonly(true);
    env.set("MUna", api)?;
    for name in ["assert", "error", "ipairs"] {
        env.set(name, lua.globals().get::<Function>(name)?)?;
    }
    env.set_readonly(true);
    Ok(env)
}

fn register_starter(lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    let mut values = args.into_iter();
    let (Some(Value::Function(callback)), None) = (values.next(), values.next()) else {
        return Err(mlua::Error::runtime(
            "MUna.on_starter expects exactly one function",
        ));
    };
    // Keep the registration occupied through the callback to reject late registrations.
    if lua
        .named_registry_value::<Option<Function>>(HOOK)?
        .is_some()
    {
        return Err(mlua::Error::runtime(
            "MUna.on_starter can only register once during load",
        ));
    }
    lua.set_named_registry_value(HOOK, callback)
}

fn no_values(values: MultiValue) -> mlua::Result<()> {
    if values.is_empty() {
        Ok(())
    } else {
        Err(mlua::Error::runtime(
            "starter modules and callbacks must not return values",
        ))
    }
}

/// Per-state budget and absolute deadline shared by all work in a preparation.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub memory_bytes: NonZeroUsize,
    pub deadline: Instant,
}

impl Limits {
    pub(crate) fn check(self) -> mlua::Result<()> {
        check_time(self.deadline)
    }
}

/// A diagnostic owned by the host. No handle to a Lua value escapes.
#[derive(Debug)]
pub struct ListenerError {
    pub module: String,
    pub event: &'static str,
    pub message: String,
}
impl fmt::Display for ListenerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}): {}", self.module, self.event, self.message)
    }
}
impl std::error::Error for ListenerError {}

/// Reject a rule which declares more than the two arguments its profile lends.
/// Luau would fill any further parameter with `nil`, so a rule expecting more
/// would decide from the wrong facts. A C function always counts as variadic.
pub(crate) fn check_arity(listener: &Function, event: &str, lent: [&str; 2]) -> mlua::Result<()> {
    let info = listener.info();
    if info.num_params <= 2 && !info.is_vararg {
        return Ok(());
    }
    let [first, second] = lent;
    let variadic = if info.is_vararg { " and `...`" } else { "" };
    Err(mlua::Error::runtime(format!(
        "{event} expects at most 2 parameters ({first}, {second}) without `...`, \
         but the rule declares {}{variadic}",
        info.num_params
    )))
}

/// Point a rejected result at the line which defines the listener.
pub(crate) fn at_listener_line(
    module: &str,
    listener: &Function,
    error: mlua::Error,
) -> mlua::Error {
    let Some(line) = listener.info().line_defined else {
        return error;
    };
    // The bare text of a runtime error, so that wrapping it does not name its kind twice.
    let message = match error {
        mlua::Error::RuntimeError(message) => message,
        other => other.to_string(),
    };
    mlua::Error::runtime(format!("{module}:{line}: {message}"))
}

/// Start the message with the phase the profile had reached when it failed.
pub(crate) fn in_phase(phase: &Cell<&str>, mut error: ListenerError) -> ListenerError {
    error.message = format!("{}: {}", phase.get(), error.message);
    error
}

impl Module {
    pub(crate) fn evaluate<'a, T>(
        &self,
        event: &'static str,
        keys: &'a [impl AsRef<str>],
        limits: Limits,
        work: impl for<'s> FnOnce(&Lua, &'s Scope<'s, 'a>, Table) -> mlua::Result<T>,
    ) -> Result<T, ListenerError> {
        self.evaluate_profile(event, limits, |lua| {
            lua.scope(|scope| {
                let classes = crate::catalog::classes(lua, scope, keys)?;
                work(lua, scope, classes)
            })
        })
    }

    pub(crate) fn evaluate_profile<T>(
        &self,
        event: &'static str,
        limits: Limits,
        work: impl FnOnce(&Lua) -> mlua::Result<T>,
    ) -> Result<T, ListenerError> {
        stage(&self.name, Phase::Load, limits.deadline, || {
            let lua = state(limits.memory_bytes, limits.deadline)?;
            work(&lua)
        })
        .map_err(|e| ListenerError {
            module: e.module,
            event,
            message: e.message,
        })
    }

    /// Invalidate the registration function before invoking any callback.
    pub(crate) fn load_listeners(
        &self,
        lua: &Lua,
        event: &'static str,
        classes: &Table,
        register: impl FnMut(MultiValue) -> mlua::Result<()>,
    ) -> mlua::Result<()> {
        self.load_profile(lua, event, Some(("classes", classes.clone())), register)
    }

    pub(crate) fn load_profile(
        &self,
        lua: &Lua,
        event: &'static str,
        capability: Option<(&str, Table)>,
        mut register: impl FnMut(MultiValue) -> mlua::Result<()>,
    ) -> mlua::Result<()> {
        lua.scope(|loading| {
            let registration = loading.create_function_mut(move |_, args| register(args))?;
            let env = environment(lua, event, registration, capability)?;
            let result: MultiValue = lua
                .load(self.code.as_ref())
                .set_name(format!("@{}", self.name))
                .set_mode(ChunkMode::Binary)
                .set_environment(env)
                .call(())?;
            if !result.is_empty() {
                return Err(mlua::Error::runtime(
                    "listener modules must not return values",
                ));
            }
            Ok(())
        })
    }
}
