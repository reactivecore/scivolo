// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSEncoding.scala
//   compiler/src/dotty/tools/dotc/core/NameOps.scala
//! The names members had in the source, which the IR keeps where they differ from their IR names.

use super::Gen;
use names::{name_kinds, nme};
use sjsir::OriginalName;
use tasty::SymbolId;

impl Gen<'_, '_> {
    /// Determines the name `s` had in the source, if its IR name differs; of a mixin accessor or
    /// forwarder, as a member of the trait it copies.
    pub fn original_name_of(&self, s: SymbolId) -> OriginalName {
        let from = self.l.mixed_in_from(s).unwrap_or(s);
        let owner = self.l.initial_owner(from).map(|o| self.l.u.binary_name(o)).unwrap_or_default();
        let name = &self.l.u.symbol(s).name;
        let unexpanded = self.l.unexpanded_name(from).filter(|u| name.ends_with(u));
        original_name(name, unexpanded.unwrap_or_else(|| unexpanded_by(name, &owner)))
    }
}

/// Determines the name a member named `name`, `unexpanded` before its expansion, had in the
/// source, if its IR name differs: `unexpanded`, a trait setter's with its suffix `_$eq`
/// (dotty's `SyntheticSetterName`), unless it is the encoded name (dotty's `originalNameOf`); a
/// constructor's default getter is named `$lessinit$greater$default$N` (dotty's
/// `DefaultGetterName`).
fn original_name(name: &str, unexpanded: &str) -> OriginalName {
    if [nme::CONSTRUCTOR, nme::STATIC_CONSTRUCTOR].contains(&name) {
        return None;
    }
    if name.strip_prefix(nme::CONSTRUCTOR).is_some_and(|rest| rest.starts_with(name_kinds::DEFAULT_GETTER)) {
        return None;
    }
    let original = match name.contains(name_kinds::TRAIT_SETTER_SEPARATOR) {
        true => {
            let getter = name.strip_suffix(name_kinds::SETTER_SUFFIX).unwrap_or(name);
            format!("{getter}{}", tasty::encode(name_kinds::SETTER_SUFFIX))
        }
        false => constructor_lambda(unexpanded),
    };
    (original != tasty::encode(name)).then(|| original.into())
}

/// Spells the constructor's `$lessinit$greater$` after the `_$`s of an unexpanded lambda name
/// `_$$lessinit$greater$$anonfun$1` as `$init$$`, the name the lambda had before its expansion.
fn constructor_lambda(name: &str) -> String {
    let rest = name.trim_start_matches(name_kinds::TERM_FILLER);
    let filler = &name[..name.len() - rest.len()];
    let init = name_kinds::unique_prefix(name_kinds::DEFAULT_GETTER_INIT);
    match rest.strip_prefix(init.as_str()) {
        Some(lambda) if !filler.is_empty() => {
            [filler, &name_kinds::unique_prefix(nme::TRAIT_CONSTRUCTOR), lambda].concat()
        }
        _ => name.to_owned(),
    }
}

/// Strips from `name` the prefix of its expansion by the class of binary name `owner`, its
/// flat name followed by `$$`, else that of a local class (`$_$` and the class's name, `$anon`
/// of an anonymous one, up to the next `$$`) or up to the first `$$` that of the trait of a super
/// accessor (dotty's `unexpandedName`).
fn unexpanded_by<'n>(name: &'n str, owner: &str) -> &'n str {
    let prefix = format!("{}{}", owner.replace('.', "$"), name_kinds::EXPAND_SEPARATOR);
    let local = format!("${}", name_kinds::TERM_FILLER);
    let other = || {
        if let Some(i) = name.find(local.as_str()) {
            let class_and_member = name.get(i + local.len() + 1..)?;
            return Some(class_and_member.split_once(name_kinds::EXPAND_SEPARATOR)?.1);
        }
        let (_, n) = name.split_once(name_kinds::EXPAND_SEPARATOR)?;
        n.starts_with(name_kinds::SUPER_PREFIX).then_some(n)
    };
    name.strip_prefix(prefix.as_str()).or_else(other).unwrap_or(name)
}
