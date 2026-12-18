//! Read-only views of the current presence. No connection or account handles.
use crate::values::text;
use mlua::{
    AnyUserData, Error, MetaMethod, MultiValue, Result, Scope, Table, UserData, UserDataFields,
    UserDataMethods, Value,
};

#[derive(Debug, PartialEq, Eq)]
pub struct Stats {
    pub strength: u32,
    pub agility: u32,
    pub vitality: u32,
    pub energy: u32,
    /// Absent for classes without command.
    pub command: Option<u32>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Character {
    pub name: String,
    pub class: String,
    pub level: u16,
    pub zen: u32,
    pub resets: u32,
    pub vip: u16,
    pub unspent_points: u32,
    pub stats: Stats,
}

/// Only the host can attach a world to a character.
#[derive(Clone, Copy)]
pub struct Player<'a> {
    pub character: &'a Character,
    pub world: u16,
}

/// The actor's GM state for one invocation in the current world.
#[derive(Clone, Copy)]
pub struct GmContext<'a> {
    pub gm_active: bool,
    /// Current-world snapshot with one entry per known permission, including denials.
    pub permissions: &'a [(&'a str, bool)],
}

impl GmContext<'_> {
    pub(crate) fn permission(self, name: &str) -> Option<bool> {
        self.permissions
            .iter()
            .find_map(|&(key, granted)| (key == name).then_some(granted))
    }
}

struct View<'a, Gm = ()> {
    player: Player<'a>,
    class: AnyUserData,
    stats: AnyUserData,
    gm: Gm,
}

pub(crate) fn reject_unknown<T, M: UserDataMethods<T>>(methods: &mut M) {
    methods.add_meta_method(MetaMethod::Index, |_, _, key: Value| -> Result<()> {
        Err(Error::runtime(format!("unknown property {key:?}")))
    });
}

impl UserData for Stats {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_field_method_get("strength", |_, v| Ok(v.strength));
        f.add_field_method_get("agility", |_, v| Ok(v.agility));
        f.add_field_method_get("vitality", |_, v| Ok(v.vitality));
        f.add_field_method_get("energy", |_, v| Ok(v.energy));
        f.add_field_method_get("command", |_, v| Ok(v.command));
    }
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        reject_unknown(methods)
    }
}

impl<Gm> View<'_, Gm> {
    fn add_player_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_field_method_get("name", |_, v| Ok(v.player.character.name.clone()));
        f.add_field_method_get("class", |_, v| Ok(v.class.clone()));
        f.add_field_method_get("level", |_, v| Ok(v.player.character.level));
        f.add_field_method_get("zen", |_, v| Ok(v.player.character.zen));
        f.add_field_method_get("resets", |_, v| Ok(v.player.character.resets));
        f.add_field_method_get("vip", |_, v| Ok(v.player.character.vip));
        f.add_field_method_get("unspent_points", |_, v| {
            Ok(v.player.character.unspent_points)
        });
        f.add_field_method_get("stats", |_, v| Ok(v.stats.clone()));
        f.add_field_method_get("world", |_, v| Ok(v.player.world));
    }
}

impl UserData for View<'_> {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        Self::add_player_fields(fields);
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        reject_unknown(methods)
    }
}

impl UserData for View<'_, GmContext<'_>> {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        Self::add_player_fields(fields);
        fields.add_field_method_get("gm_active", |_, v| Ok(v.gm.gm_active));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("has_permission", |_, v, mut args: MultiValue| {
            let [permission] = args.make_contiguous() else {
                return Err(Error::runtime("expected exactly one permission"));
            };
            let permission = text(permission, "permission")?;
            v.gm.permission(&permission)
                .ok_or_else(|| Error::runtime(format!("unknown permission {permission:?}")))
        });
        reject_unknown(methods);
    }
}

impl<'a> Player<'a> {
    pub(crate) fn lend<'s>(self, scope: &'s Scope<'s, 'a>, classes: &Table) -> Result<AnyUserData> {
        scope.create_userdata(self.view(scope, classes, ())?)
    }

    pub(crate) fn lend_with_gm<'s>(
        self,
        scope: &'s Scope<'s, 'a>,
        classes: &Table,
        gm: GmContext<'a>,
    ) -> Result<AnyUserData> {
        scope.create_userdata(self.view(scope, classes, gm)?)
    }

    fn view<'s, Gm>(
        self,
        scope: &'s Scope<'s, 'a>,
        classes: &Table,
        gm: Gm,
    ) -> Result<View<'a, Gm>> {
        Ok(View {
            player: self,
            class: classes.get(self.character.class.as_str())?,
            stats: scope.create_userdata_ref(&self.character.stats)?,
            gm,
        })
    }
}

pub(crate) fn declarations(keys: &[&str], profile: &str) -> String {
    let mut s = include_str!("player.d.luau").to_owned();
    crate::starter::catalog(&mut s, "Classes", keys, "CharacterClass");
    s.push_str("\ndeclare classes: Classes\n");
    s.push_str(profile);
    s
}
