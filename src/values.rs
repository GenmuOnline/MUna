//! Strict decoding at the script boundary. mlua's standard conversions accept
//! numeric strings and discard surplus arguments, both undesirable in a policy.
use mlua::{Error, Lua, Result, Table, Value};

pub(crate) fn text(value: &Value, name: &str) -> Result<String> {
    if let Value::String(s) = value {
        let s = s.to_str()?;
        if !s.is_empty() && !s.contains('\0') {
            return Ok(s.to_string());
        }
    }
    Err(Error::runtime(format!(
        "{name} must be nonempty UTF-8 text without NUL"
    )))
}

pub(crate) fn number<T: TryFrom<u32>>(value: &Value, name: &str) -> Result<T> {
    let n = match value {
        Value::Integer(n) => u32::try_from(*n).ok(),
        Value::Number(n) if *n >= 0.0 && *n <= u32::MAX as f64 && n.fract() == 0.0 => {
            Some(*n as u32)
        }
        _ => None,
    };
    n.and_then(|n| T::try_from(n).ok())
        .ok_or_else(|| Error::runtime(format!("invalid unsigned integer for {name}")))
}

pub(crate) fn plain<'a>(value: &'a Value, name: &str) -> Result<&'a Table> {
    if let Value::Table(t) = value
        // `metatable` panics when mlua cannot grow its reference stack. Review this
        // hidden API whenever the `mlua` pin changes.
        && !t.has_metatable()
    {
        return Ok(t);
    }
    Err(Error::runtime(format!("expected a plain {name} table")))
}

// Suggest a single insertion, deletion, substitution or adjacent transposition.
pub(crate) fn close(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let i = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[i..], &b[i..]);
    match x.len().cmp(&y.len()) {
        std::cmp::Ordering::Less => x == &y[1..],
        std::cmp::Ordering::Greater => &x[1..] == y,
        std::cmp::Ordering::Equal => {
            x.get(1..) == y.get(1..)
                || (x.len() >= 2 && x[0] == y[1] && x[1] == y[0] && x[2..] == y[2..])
        }
    }
}

pub(crate) fn seal(lua: &Lua, table: &Table, name: &'static str) -> Result<()> {
    seal_with_optional(lua, table, name, None)
}

pub(crate) fn seal_with_optional(
    lua: &Lua,
    table: &Table,
    name: &'static str,
    optional: Option<&'static str>,
) -> Result<()> {
    let meta = lua.create_table()?;
    meta.set(
        "__index",
        lua.create_function(move |_, (t, key): (Table, Value)| -> Result<Value> {
            let key = text(&key, "member")?;
            if optional == Some(key.as_str()) {
                return Ok(Value::Nil);
            }
            let mut suggestion = None;
            t.for_each::<String, Value>(|candidate, _| {
                if close(&key, &candidate) && suggestion.as_ref().is_none_or(|s| &candidate < s) {
                    suggestion = Some(candidate);
                }
                Ok(())
            })?;
            if let Some(candidate) = optional
                && close(&key, candidate)
                && suggestion.as_ref().is_none_or(|s| candidate < s.as_str())
            {
                suggestion = Some(candidate.to_owned());
            }
            let hint = suggestion
                .map(|s| format!("; did you mean {name}.{s}?"))
                .unwrap_or_default();
            Err(Error::runtime(format!("unknown {name}.{key}{hint}")))
        })?,
    )?;
    meta.set_readonly(true);
    table.set_metatable(Some(meta))?;
    table.set_readonly(true);
    Ok(())
}

/// Seal a dense list lent to a rule. Iteration reads past the last element, so
/// numeric keys stay absent while a misspelled member fails the evaluation.
pub(crate) fn seal_list(lua: &Lua, list: &Table, name: &'static str) -> Result<()> {
    let meta = lua.create_table()?;
    meta.set(
        "__index",
        lua.create_function(move |_, (_, key): (Table, Value)| match key {
            Value::Integer(_) | Value::Number(_) => Ok(Value::Nil),
            _ => Err(Error::runtime(format!("unknown {name} member"))),
        })?,
    )?;
    meta.set_readonly(true);
    list.set_metatable(Some(meta))?;
    list.set_readonly(true);
    Ok(())
}

pub(crate) fn insert(table: &Table, key: &str, value: impl mlua::IntoLua) -> Result<()> {
    if key.is_empty() || key.contains('\0') || !matches!(table.raw_get::<Value>(key)?, Value::Nil) {
        return Err(Error::runtime(format!(
            "invalid or duplicate catalog key {key:?}"
        )));
    }
    table.raw_set(key, value)
}

/// Scope methods independently of the receiver and check the implicit self argument.
pub(crate) fn method<'s, 'a, R: mlua::IntoLuaMulti>(
    scope: &'s mlua::Scope<'s, 'a>,
    table: &Table,
    name: &'static str,
    call: impl Fn(&[Value]) -> Result<R> + 's,
) -> Result<()> {
    let receiver = table.clone();
    table.set(
        name,
        scope.create_function(move |_, mut args: mlua::MultiValue| {
            if !matches!(args.pop_front(),Some(Value::Table(t)) if t==receiver) {
                return Err(Error::runtime(format!("invalid receiver for {name}")));
            }
            call(args.make_contiguous())
        })?,
    )
}
