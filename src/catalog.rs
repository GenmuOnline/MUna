//! Typed views into one generation. All game calculations belong to the host.
use crate::{
    Limits, Module, StarterArgs,
    values::{close, insert, number, plain, seal, text},
};
use mlua::{
    Error, Lua, MetaMethod, MultiValue, Result, Scope, Table, UserData, UserDataFields,
    UserDataMethods, Value,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::{NonZeroU8, NonZeroUsize},
    time::Instant,
};

/// The host adapts its own definition, including its upgrade validation.
pub trait ItemDefinition {
    fn key(&self) -> &str;
    fn durability(&self) -> u8;
    fn required_strength(&self, level: u8) -> std::result::Result<u32, String>;
}

/// Only these classes and definitions are visible to the current generation.
pub struct Catalog<'a> {
    pub classes: &'a [&'a str],
    pub items: &'a [&'a dyn ItemDefinition],
}

/// An owned request. Validate against the generation and inventory before use.
#[derive(Debug, PartialEq, Eq)]
pub struct StarterGrant {
    /// One-based call site, for placement errors reported later by the host.
    pub line: usize,
    pub item: String,
    pub level: u8,
    pub durability: Option<u8>,
    pub count: NonZeroU8,
    pub slot: Option<u8>,
    pub options: BTreeMap<String, u8>,
}

/// Check the host's class keys in Rust, before any module runs.
pub(crate) fn host_keys<'a>(classes: &[&'a str], limits: Limits) -> Result<BTreeSet<&'a str>> {
    let mut keys = BTreeSet::new();
    for &key in classes {
        limits.check()?;
        if key.is_empty() || key.contains('\0') || !keys.insert(key) {
            return Err(Error::runtime(format!(
                "invalid or duplicate catalog key {key:?}"
            )));
        }
    }
    Ok(keys)
}

/// The suggestion to append when the host lends an unknown class.
pub(crate) fn class_hint(class: &str, keys: &BTreeSet<&str>) -> String {
    keys.iter()
        .find(|key| close(class, key))
        .map(|key| format!("; did you mean classes.{key}?"))
        .unwrap_or_default()
}

struct Class<'a>(&'a str);
impl UserData for Class<'_> {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("key", |_, class| Ok(class.0.to_owned()));
    }
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |_, _, k: Value| -> Result<()> {
            Err(Error::runtime(format!("unknown class member {k:?}")))
        });
    }
}

pub(crate) fn classes<'s, 'a>(
    lua: &Lua,
    scope: &'s Scope<'s, 'a>,
    keys: &'a [impl AsRef<str>],
) -> Result<Table> {
    let t = lua.create_table()?;
    for key in keys {
        let key = key.as_ref();
        insert(&t, key, scope.create_userdata(Class(key))?)?;
    }
    seal(lua, &t, "classes")?;
    Ok(t)
}

struct Definition<'a>(&'a dyn ItemDefinition);
impl UserData for Definition<'_> {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("key", |_, item| Ok(item.0.key().to_owned()));
        fields.add_field_method_get("durability", |_, item| Ok(item.0.durability()));
    }
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("required_strength", |_, item, mut args: MultiValue| {
            let [level] = args.make_contiguous() else {
                return Err(Error::runtime("expected one upgrade level"));
            };
            item.0
                .required_strength(number(level, "level")?)
                .map_err(Error::runtime)
        });
        methods.add_meta_method(MetaMethod::Index, |_, _, k: Value| -> Result<()> {
            Err(Error::runtime(format!("unknown item member {k:?}")))
        });
    }
}

/// The reverse table accepts only the exact handles minted for this call.
fn items<'s, 'a>(
    lua: &Lua,
    scope: &'s Scope<'s, 'a>,
    definitions: &'a [&'a dyn ItemDefinition],
    limits: Limits,
) -> Result<(Table, Table)> {
    let items = lua.create_table()?;
    let keys = lua.create_table()?;
    for item in definitions {
        limits.check()?;
        let key = item.key();
        let view = scope.create_userdata(Definition(*item))?;
        insert(&items, key, view.clone())?;
        keys.raw_set(view, key)?;
    }
    seal(lua, &items, "items")?;
    Ok((items, keys))
}

impl Module {
    /// Prepare a private batch for one class with a host-supplied remaining copy budget.
    pub fn prepare_kit(
        &self,
        catalog: Catalog<'_>,
        class: &str,
        mut remaining: usize,
        memory: NonZeroUsize,
        deadline: Instant,
    ) -> std::result::Result<Vec<StarterGrant>, crate::Error> {
        let mut batch = Vec::new();
        self.run(memory, deadline, |lua, scope| {
            let classes = classes(lua, scope, catalog.classes)?;
            let kit = lua.create_table()?;
            kit.set("class", classes.get::<mlua::AnyUserData>(class)?)?;
            let (items, keys) = items(
                lua,
                scope,
                catalog.items,
                Limits {
                    memory_bytes: memory,
                    deadline,
                },
            )?;
            let receiver = kit.clone();
            let grants = &mut batch;
            kit.set(
                "add",
                scope.create_function_mut(move |lua, mut args: MultiValue| {
                    let [Value::Table(this), Value::UserData(item), rest @ ..] =
                        args.make_contiguous()
                    else {
                        return Err(Error::runtime("use kit:add with a borrowed item"));
                    };
                    if *this != receiver || rest.len() > 1 {
                        return Err(Error::runtime("invalid kit:add call"));
                    }
                    let key = keys.raw_get::<Option<String>>(&*item)?.ok_or_else(|| {
                        Error::runtime("expected a definition of this generation")
                    })?;
                    let line = lua
                        .inspect_stack(1, |frame| frame.current_line())
                        .flatten()
                        .ok_or_else(|| Error::runtime("missing kit:add call site"))?;
                    let grant = StarterGrant::parse(key, line, rest.first())?;
                    remaining = remaining
                        .checked_sub(usize::from(grant.count.get()))
                        .ok_or_else(|| Error::runtime("starter copy limit exceeded"))?;
                    grants.push(grant);
                    Ok(())
                })?,
            )?;
            seal(lua, &kit, "kit")?;
            Ok(StarterArgs {
                kit,
                items,
                classes,
            })
        })?;
        Ok(batch)
    }
}

impl StarterGrant {
    fn parse(item: String, line: usize, settings: Option<&Value>) -> Result<Self> {
        let mut grant = Self {
            line,
            item,
            level: 0,
            durability: None,
            count: NonZeroU8::MIN,
            slot: None,
            options: BTreeMap::new(),
        };
        if let Some(value) = settings
            && !matches!(value, Value::Nil)
        {
            plain(value, "settings")?.for_each::<Value, Value>(|key, v| {
                let key = text(&key, "setting")?;
                match key.as_str() {
                    "level" => grant.level = number(&v, &key)?,
                    "count" => {
                        grant.count = NonZeroU8::new(number(&v, &key)?)
                            .ok_or_else(|| Error::runtime("count must be positive"))?
                    }
                    "slot" => grant.slot = Some(number(&v, &key)?),
                    "durability" => grant.durability = Some(number(&v, &key)?),
                    "options" => plain(&v, "options")?.for_each::<Value, Value>(|k, n| {
                        let name = text(&k, "option")?;
                        if !matches!(
                            name.as_str(),
                            "luck" | "skill" | "excellent" | "additional" | "wing_special"
                        ) {
                            return Err(Error::runtime(format!("unknown option {name}")));
                        }
                        let grade = number(&n, &name)?;
                        grant.options.insert(name, grade);
                        Ok(())
                    })?,
                    _ => return Err(Error::runtime(format!("unknown starter setting {key}"))),
                }
                Ok(())
            })?;
        }
        if grant.slot.is_some() && grant.count.get() != 1 {
            return Err(Error::runtime("a fixed slot requires one copy"));
        }
        Ok(grant)
    }
}
