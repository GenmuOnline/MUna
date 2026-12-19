use std::{collections::BTreeSet, fmt::Write};

use mlua::Table;

/// Scoped arguments prepared by the host for a single class.
pub struct StarterArgs {
    /// The current class and a host method which records an addition.
    pub kit: Table,
    /// Read-only catalog of item definitions by generation key.
    pub items: Table,
    /// Read-only catalog of classes, including the object used for kit.class.
    pub classes: Table,
}

/// Produce an editor declaration file for this generation.
/// Luau cannot name properties containing NUL, so these are omitted.
/// Duplicate keys collapse to one member. Keys are emitted in lexical order.
pub fn declarations(classes: &[&str], items: &[&str]) -> String {
    let mut out = concat!(
        include_str!("item.d.luau"),
        "\n",
        include_str!("starter.d.luau")
    )
    .to_owned();
    catalog(&mut out, "Classes", classes, "CharacterClass");
    catalog(&mut out, "Items", items, "ItemDefinition");
    out.push_str(
        "\ndeclare MUna: {\n    read on_starter: (callback: (kit: StarterKit, items: Items, classes: Classes) -> ()) -> (),\n}\n",
    );
    out
}

pub(crate) fn catalog(out: &mut String, name: &str, keys: &[&str], definition: &str) {
    writeln!(out, "\nexport type {name} = {{").unwrap();
    for key in keys.iter().copied().collect::<BTreeSet<_>>() {
        if key.contains('\0') {
            continue;
        }
        out.push_str("    read ");
        write_member(out, key);
        writeln!(out, ": {definition},").unwrap();
    }
    out.push_str("}\n");
}

pub(crate) fn identifier(key: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in",
        "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
    ];
    key.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && !KEYWORDS.contains(&key)
}

fn write_member(out: &mut String, key: &str) {
    if identifier(key) {
        out.push_str(key);
        return;
    }
    out.push_str("[\"");
    for c in key.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\0'..='\x1f' | '\x7f' => write!(out, "\\{:03}", c as u8).unwrap(),
            _ => out.push(c),
        }
    }
    out.push_str("\"]");
}
