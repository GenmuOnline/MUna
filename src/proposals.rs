use crate::{
    Limits, ListenerError, Module, player,
    values::{insert, seal},
};
use mlua::{
    AnyUserData, Error, Function, Lua, MultiValue, Result, Scope, Table, UserData, UserDataFields,
    UserDataMethods, Value,
};

pub(crate) struct Opaque;
impl UserData for Opaque {}

struct ItemReference<'a>(&'a str);

impl UserData for ItemReference<'_> {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("key", |lua, item| lua.create_string(item.0));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        player::reject_unknown(methods);
    }
}

pub(crate) fn item_references<'s, 'a>(
    lua: &Lua,
    scope: &'s Scope<'s, 'a>,
    item_keys: &[&'a str],
    limits: Limits,
) -> Result<(Table, Table)> {
    named_references(lua, "items", item_keys.iter().copied(), limits, |key| {
        scope.create_userdata(ItemReference(key))
    })
}

pub(crate) fn references<'s, 'a, 'keys>(
    lua: &Lua,
    scope: &'s Scope<'s, 'a>,
    namespace: &'static str,
    names: impl IntoIterator<Item = &'keys str>,
    limits: Limits,
) -> Result<(Table, Table)> {
    named_references(lua, namespace, names, limits, |_| {
        scope.create_userdata(Opaque)
    })
}

fn named_references<'keys>(
    lua: &Lua,
    namespace: &'static str,
    names: impl IntoIterator<Item = &'keys str>,
    limits: Limits,
    mint: impl Fn(&'keys str) -> Result<AnyUserData>,
) -> Result<(Table, Table)> {
    let views = lua.create_table()?;
    let keys = lua.create_table()?;
    for name in names {
        limits.check()?;
        let view = mint(name)?;
        insert(&views, name, view.clone())?;
        keys.raw_set(view, name)?;
    }
    seal(lua, &views, namespace)?;
    Ok((views, keys))
}

pub(crate) fn reference_key(keys: &Table, reference: &Value, expected: &str) -> Result<String> {
    if let Value::UserData(reference) = reference
        && let Some(key) = keys.raw_get::<Option<String>>(reference)?
    {
        return Ok(key);
    }
    Err(Error::runtime(format!(
        "expected {expected} from this call"
    )))
}

pub(crate) fn reject_values(values: MultiValue, event: &str) -> Result<()> {
    if values.is_empty() {
        Ok(())
    } else {
        Err(Error::runtime(format!(
            "{event} callback must not return values"
        )))
    }
}

pub(crate) fn item_declarations(items: &[&str]) -> String {
    let mut out = "export type ItemReference = { read key: string }\n".to_owned();
    crate::starter::catalog(&mut out, "Items", items, "ItemReference");
    out
}

impl Module {
    pub(crate) fn evaluate_proposal<'a, T>(
        &self,
        event: &'static str,
        limits: Limits,
        work: impl for<'s> FnOnce(&Lua, &'s Scope<'s, 'a>, Function) -> Result<T>,
    ) -> std::result::Result<T, ListenerError> {
        self.evaluate_profile(event, limits, |lua| {
            let mut listener = None;
            self.load_profile(lua, event, None, |mut args| {
                let [Value::Function(callback)] = args.make_contiguous() else {
                    return Err(Error::runtime(format!(
                        "MUna.{event} expects exactly one function"
                    )));
                };
                if listener.replace(callback.clone()).is_some() {
                    return Err(Error::runtime(format!("duplicate {event}")));
                }
                Ok(())
            })?;
            let listener = listener.ok_or_else(|| Error::runtime(format!("missing {event}")))?;
            lua.scope(|scope| work(lua, scope, listener))
        })
    }
}
