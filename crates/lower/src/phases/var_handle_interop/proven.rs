// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/VarHandleInterop.scala
//! The lookups and class literals a `VarHandle` lookup proves its field by (nscplugin's
//! `provenLookup` and `classLiteral`).

use super::trees::widened;
use crate::Lower;
use crate::definitions::{NativeVarHandles, PRIMITIVES, boxed_class};
use names::nme;
use tasty::{SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// `Predef.classOf` by its class's and its name.
const PREDEF: &str = "scala.Predef$";
const CLASS_OF: &str = "classOf";

/// The name of the static fields of the box classes holding the classes of the primitives.
const PRIMITIVE_CLASS: &str = "TYPE";

/// The class whose privileges lookup `t` has, if proven: the class enclosing `owner` for
/// `MethodHandles.lookup()`, `D` for `privateLookupIn(classOf[D], l)` of a proven `l`
/// (nscplugin's `provenLookup`).
pub fn proven_lookup(
    l: &mut Lower,
    defs: &NativeVarHandles,
    t: TNodeId,
    owner: SymbolId,
) -> Option<SymbolId> {
    let t = l.tpd.strip_typed(t);
    match *l.tpd.tree(t) {
        Tree::Inlined { bindings, expansion, .. } if l.tpd.items(bindings).is_empty() => {
            proven_lookup(l, defs, expansion, owner)
        }
        Tree::Apply { fun, args } => {
            let m = l.tpd.sym(fun)?;
            let args = l.tpd.items(args).to_vec();
            if same_method(l, m, defs.lookup) && args.is_empty() {
                return enclosing_class(l, owner);
            }
            let (true, &[target, caller]) = (same_method(l, m, defs.private_lookup_in), &args[..]) else {
                return None;
            };
            proven_lookup(l, defs, caller, owner)?;
            let tpe = class_literal(l, target)?;
            let c = l.u.class_symbol(tpe)?;
            let primitive = l.primitive_of_class(c).is_some() || c == l.u.defn().unit;
            (l.u.is_class(c) && !primitive).then_some(c)
        }
        _ => None,
    }
}

/// Whether `m` is `d` or, in javalib's build, its namesake of the same class name: javalib's
/// sources call javalib's `MethodHandles`, the JDK stubs declare the JDK's.
pub fn same_method(l: &Lower, m: SymbolId, d: SymbolId) -> bool {
    let (a, b) = (l.u.symbol(m), l.u.symbol(d));
    m == d
        || a.name == b.name && a.owner.zip(b.owner).is_some_and(|(x, y)| l.u.full_name(x) == l.u.full_name(y))
}

/// The class `classOf[T]` or a box class's `TYPE` `t` stands for (nscplugin's `classLiteral`).
pub fn class_literal(l: &mut Lower, t: TNodeId) -> Option<TypeId> {
    let t = l.tpd.strip_typed(t);
    match *l.tpd.tree(t) {
        Tree::ClassLiteral { tpe } => Some(tpe),
        Tree::TypeApply { fun, args } => {
            let m = l.tpd.sym(fun)?;
            let owner = l.u.symbol(m).owner?;
            let &[arg] = l.tpd.items(args) else { return None };
            let class_of = l.u.symbol(m).name == CLASS_OF && l.u.full_name(owner) == PREDEF;
            class_of.then(|| widened(l, l.tpd.tpe(arg)))
        }
        Tree::Select { .. } => {
            let s = l.tpd.sym(t)?;
            let owner = l.u.symbol(s).owner?;
            let owner = l.u.full_name(owner);
            let owner = owner.strip_suffix('$').unwrap_or(&owner);
            let &(name, _) = PRIMITIVES.iter().find(|&&(_, c)| boxed_class(c) == Some(owner))?;
            (l.u.symbol(s).name == PRIMITIVE_CLASS).then(|| l.u.class_ref(&format!("scala.{name}")))
        }
        _ => None,
    }
}

/// Whether `t` is `receiver.getClass`, cast or ascribed, the class nscplugin's `classLiteral` also
/// takes for an atomic field updater.
pub fn is_get_class(l: &Lower, mut t: TNodeId) -> bool {
    loop {
        t = l.tpd.strip_typed(t);
        let name = l.tpd.sym(t).map(|s| l.u.symbol(s).name.as_str());
        match *l.tpd.tree(t) {
            Tree::TypeApply { fun, .. } | Tree::Apply { fun, .. } => t = fun,
            Tree::Select { qualifier, .. }
                if name.is_some_and(|n| n == nme::AS_INSTANCE_OF || n == nme::AS_INSTANCE_OF_PM) =>
            {
                t = qualifier
            }
            _ => return name == Some(nme::GET_CLASS),
        }
    }
}

/// The class enclosing `s` or `s` if a class.
pub fn enclosing_class(l: &Lower, mut s: SymbolId) -> Option<SymbolId> {
    while !l.u.is_class(s) {
        s = l.u.symbol(s).owner?;
    }
    Some(s)
}
