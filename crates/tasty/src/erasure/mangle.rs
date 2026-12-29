// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nir/src/main/scala/scala/scalanative/nir/Mangle.scala
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenName.scala
//! Scala Native's mangled member names (`nir/Mangle.scala`, nscplugin's `NirGenName`) of
//! methods, from their erased types.

use super::Erased;
use crate::symbols::encode;
use crate::tags::{ERASED, INLINE, PRIVATE};
use crate::types::{Type, TypeId};
use crate::{Kind, SymbolId, Universe};
use names::{name_kinds, nme};

/// `id` as a mangled identifier: its length in UTF-16 units, a `-` if it starts with a digit or
/// `-`, then itself.
fn ident(id: &str) -> String {
    let dash = if id.starts_with(|c: char| c.is_ascii_digit() || c == '-') { "-" } else { "" };
    format!("{}{dash}{id}", id.encode_utf16().count())
}

pub fn mangle(e: &Erased) -> String {
    match e {
        Erased::Prim(p) => char::from(p.descriptor.to_ascii_lowercase()).to_string(),
        Erased::RawPtr => "R_".into(),
        Erased::RawSize => "w".into(),
        Erased::Unit => "u".into(),
        Erased::Nothing => "n".into(),
        Erased::Null => "l".into(),
        Erased::Class(name) => format!("L{}", ident(name)),
        Erased::Array(elem) => format!("LA{}_", mangle(elem)),
        Erased::Value(_, underlying) => mangle(underlying),
    }
}

impl Universe {
    /// The mangled signature of public method `def`, e.g. `D3mapL15scala.Function1L12scala.OptionEO`,
    /// under its `@targetName` if it has one; `None` unless it is a public instance method that
    /// exists at run time: not erased, not a super accessor, not `inline` unless it overrides a
    /// method that is not, not an extern, not a member of `Any`, `Object`'s `eq`, `ne` and
    /// `synchronized`, or `String`'s `+`.
    pub fn method_signature(&mut self, def: SymbolId) -> Option<String> {
        let s = self.symbol(def);
        let runtime = !s.flags.has(PRIVATE) && !s.flags.has(ERASED);
        if s.kind != Kind::Def
            || !runtime
            || s.name == nme::CONSTRUCTOR
            || s.name.starts_with(name_kinds::SUPER_PREFIX)
        {
            return None;
        }
        if s.is_extern || s.owner.is_some_and(|o| self.symbol(o).is_extern) {
            return None;
        }
        let builtins = self.defn();
        let primitive = match s.owner {
            Some(o) if o == builtins.any => true,
            Some(o) if o == builtins.object => {
                matches!(s.name.as_str(), nme::REF_EQ | nme::REF_NE | nme::SYNCHRONIZED)
            }
            Some(o) if s.name == nme::ADD => self.full_name(o) == crate::defn::STRING,
            _ => false,
        };
        if primitive {
            return None;
        }
        if s.flags.has(INLINE) && !self.overrides_plain(def) {
            return None;
        }
        let s = self.symbol(def);
        let name = encode(s.target.as_deref().unwrap_or(&s.name));
        let (params, result) = self.erased_method(def);
        let mut out = format!("D{}", ident(&name));
        for p in &params {
            out.push_str(&mangle(p));
        }
        out.push_str(&mangle(&result));
        out.push_str("EO");
        Some(out)
    }

    /// The erased parameter types of method `def`, `Unit` boxed, and its erased result type, also
    /// boxed for a value or a type not equal to `Unit` (dotty's `eraseResult`); a type parameter
    /// erases to its upper bound.
    pub fn erased_method(&mut self, def: SymbolId) -> (Vec<Erased>, Erased) {
        self.erased_method_as(def, false)
    }

    /// `erased_method` with value classes semi-erased (`erase_value`).
    pub fn erased_method_value(&mut self, def: SymbolId) -> (Vec<Erased>, Erased) {
        self.erased_method_as(def, true)
    }

    /// The erasure of method `def`, as Scala 2 erases it for a method of a Scala 2 class that is
    /// not inline (dotty's `SourceLanguage`).
    fn erased_method_as(&mut self, def: SymbolId, semi: bool) -> (Vec<Erased>, Erased) {
        if let Some(e) = self.erased_memo(def, semi).cloned() {
            debug_assert_eq!(
                e,
                self.erase_method_of(def, semi),
                "remembered erasure of {}",
                self.full_name(def)
            );
            return e;
        }
        if let Some(e) = self.classfile_erasure(def) {
            return e;
        }
        let generation = self.generation();
        let erased = self.erase_method_of(def, semi);
        self.remember_erased((def, semi), generation, &erased);
        erased
    }

    fn erase_method_of(&mut self, def: SymbolId, semi: bool) -> (Vec<Erased>, Erased) {
        let language = self.erasure_language(def);
        let previous = self.set_erasure_language(language);
        let pseudo_unions = self.set_pseudo_unions(self.scala2_erasure() && self.modes.scala_js);
        let (info, val) = (self.info(def), self.symbol(def).kind == Kind::Val);
        let erased = self.erase_method(info, val, semi);
        self.set_pseudo_unions(pseudo_unions);
        self.set_erasure_language(previous);
        erased
    }

    /// `erased_method` of a method of type `info`.
    pub fn erased_method_type(&mut self, info: TypeId) -> (Vec<Erased>, Erased) {
        self.erase_method(info, false, false)
    }

    /// `erased_method_type` with value classes semi-erased (`erase_value`).
    pub fn erased_method_value_type(&mut self, info: TypeId) -> (Vec<Erased>, Erased) {
        self.erase_method(info, false, true)
    }

    fn erase_method(&mut self, mut t: TypeId, val: bool, semi: bool) -> (Vec<Erased>, Erased) {
        let erase = |u: &mut Self, t| if semi { u.erase_value(t) } else { u.erase(t) };
        let (mut params, mut bounds, mut clauses) = (Vec::new(), Vec::new(), Vec::new());
        loop {
            match *self.ty(t) {
                Type::Poly { binder, params: ps, result } => {
                    bounds.push((binder, self.params_of(ps).iter().map(|&(_, b)| b).collect::<Vec<_>>()));
                    t = result;
                }
                Type::Method { binder, params: ps, result, .. } => {
                    params.extend(self.params_of(ps).iter().map(|&(_, p)| p));
                    clauses.push((binder, self.params_of(ps).to_vec()));
                    t = result;
                }
                _ => break,
            }
        }
        params.retain(|&p| !self.is_erased_param(p));
        let t = self.singleton_params_widened(t, &clauses);
        let params = params
            .into_iter()
            .map(|p| {
                let p = self.singleton_params_widened(p, &clauses);
                let p = self.upper_bound(p, &bounds);
                erase(self, p).boxing_unit()
            })
            .collect();
        let dealiased = self.dealias_opaque(t);
        let unit = self.class_name(dealiased).is_some_and(|c| c == crate::defn::UNIT);
        let t = self.upper_bound(t, &bounds);
        match erase(self, t) {
            Erased::Unit if val || !unit => (params, Erased::boxed_unit()),
            e => (params, e),
        }
    }

    /// Whether `def` overrides a method of a base class of its owner that is neither `inline`
    /// nor private and has the same name and erased parameter types.
    fn overrides_plain(&mut self, def: SymbolId) -> bool {
        let Some(owner) = self.symbol(def).owner.filter(|&o| self.symbol(o).kind == Kind::Class) else {
            return false;
        };
        let name = self.symbol(def).name.clone();
        let (params, _) = self.erased_method(def);
        for base in self.linearization(owner).into_iter().skip(1) {
            for m in self.decls_named(base, &name) {
                let f = self.symbol(m).flags;
                if self.symbol(m).kind == Kind::Def
                    && !f.has(INLINE)
                    && !f.has(PRIVATE)
                    && self.erased_method(m).0 == params
                {
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{Erased, ident, mangle};
    use crate::defn::PrimitiveClass;

    #[test]
    fn mangles_like_scala_native() {
        assert_eq!(ident("map"), "3map");
        assert_eq!(ident("1st"), "3-1st");
        assert_eq!(ident("-x"), "2--x");
        assert_eq!(ident("ü"), "1ü");
        assert_eq!(ident("𝔸"), "2𝔸");
        let array = |e: Erased| Erased::Array(Box::new(e));
        let cases = [
            (Erased::Prim(&PrimitiveClass::BOOLEAN), "z"),
            (Erased::Prim(&PrimitiveClass::LONG), "j"),
            (Erased::RawSize, "w"),
            (Erased::RawPtr, "R_"),
            (Erased::Unit, "u"),
            (Erased::Nothing, "n"),
            (Erased::Null, "l"),
            (Erased::Class("scala.Option".into()), "L12scala.Option"),
            (array(Erased::Prim(&PrimitiveClass::INT)), "LAi_"),
            (array(array(Erased::string())), "LALAL16java.lang.String__"),
            (
                Erased::Value("scala.runtime.RichInt".into(), Box::new(Erased::Prim(&PrimitiveClass::INT))),
                "i",
            ),
        ];
        for (e, expected) in cases {
            assert_eq!(mangle(&e), expected, "{e:?}");
        }
    }
}
