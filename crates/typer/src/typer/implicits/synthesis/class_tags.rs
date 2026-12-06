// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//   compiler/src/dotty/tools/dotc/typer/Synthesizer.scala
//! Synthesized `ClassTag[T]` (dotty's `synthesizedClassTag`): `ClassTag[E].wrap` for an array
//! `T = Array[E]`; `ClassTag.Unit`, `ClassTag.Any` or `ClassTag.AnyVal`; else
//! `ClassTag.apply[T](classOf[C])` for the class `C` that `T` erases to, an opaque type seen
//! from outside among them.

use super::Synthesizer;
use super::class_tag_erasure::{erased_class_type, has_stable_erasure};
use crate::defn::{ARRAY, CLASS_TAG};
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::type_ops::TypeOps;
use crate::typer::{Refusal, Typer};
use names::nme;
use tasty::{Kind, SymbolId, Type, TypeId, TypeVars, Universe};

/// How many type variables instantiating the argument of a class tag passes at most.
const MAX_INSTANTIATIONS: u32 = 8;
/// Why a `ClassTag` is not synthesized when its class or companion is missing.
const NO_CLASS_TAG: Refusal = Refusal::gap("ClassTag");
/// Why a `ClassTag` is not synthesized when `ClassTag.apply` is missing.
const NO_APPLY: Refusal = Refusal::gap("ClassTag.apply");
/// Why a class literal is not made when `java.lang.Class` is missing.
pub const NO_CLASS_CLASS: Refusal = Refusal::gap("java.lang.Class");
const OF_BOTTOM: Refusal = Refusal::gap("class tag of a bottom type");
const OF_SPECIAL_ALIAS: Refusal = Refusal::gap("class tag of an alias of a special class");
const OF_NO_CLASS: Refusal = Refusal::gap("class tag of a type erasing to no class");
const OF_OPEN_JUNCTION: Refusal = Refusal::gap("class tag of an intersection or union with a type variable");
const OF_UNDETERMINED: Refusal = Refusal::gap("class tag of an undetermined type");
/// The refusals of a `ClassTag` for its type argument; a pattern's type test treats them as no tag.
pub const CLASS_TAG_GAPS: [Refusal; 5] =
    [OF_BOTTOM, OF_SPECIAL_ALIAS, OF_NO_CLASS, OF_OPEN_JUNCTION, OF_UNDETERMINED];

impl Synthesizer {
    /// Synthesizes `ClassTag[arg]`, inferring the type arguments still open in `arg`; `None` where
    /// `arg` has no single runtime class, e.g. an abstract type or an unbounded type parameter.
    pub fn class_tag(self, t: &mut Typer<'_>, arg: TypeId) -> Result<Option<TNodeId>, Refusal> {
        let Some(arg) = class_tag_arg(t, arg)? else { return Ok(None) };
        let dealiased = t.u.dealias(arg);

        let array_elem = match t.is_opaque_ref(dealiased) {
            true => None,
            false => t.types().class_args(dealiased, ARRAY),
        };
        if let Some(&[elem]) = array_elem.as_deref() {
            return self.array_tag(t, elem).map(Some);
        }

        if !has_stable_erasure(t, arg) {
            return Ok(None);
        }
        if is_bottom(t.u, arg) {
            return Err(OF_BOTTOM);
        }

        let module = t.resolve_full_name(CLASS_TAG, false).ok_or(NO_CLASS_TAG)?;
        let module_ref = (module, crate::defn::type_ref(t.u, module));
        if let Some(special) = special_class_name(t, dealiased) {
            return self.special_tag(t, arg, module_ref, special).map(Some);
        }
        self.applied_tag(t, arg, module_ref).map(Some)
    }

    /// `ClassTag[elem].wrap`, the tag of `Array[elem]`.
    fn array_tag(self, t: &mut Typer<'_>, elem: TypeId) -> Result<TNodeId, Refusal> {
        let at = self.at;
        let class_tag = t.resolve_full_name(CLASS_TAG, true).ok_or(NO_CLASS_TAG)?;
        let elem_tag = crate::defn::applied(t.u, class_tag, vec![elem]);
        let elem_tag = t.implicit_arg(elem_tag, at, self.ctx, self.depth + 1)?;
        let wrap = t.u.decl(class_tag, nme::WRAP).ok().and_then(|d| d.first().copied());
        let wrap = wrap.ok_or(Refusal::gap("ClassTag.wrap"))?;
        let prefix = t.tpd.tpe(elem_tag);
        let prefix = t.widen_if_unstable(prefix);
        let tpe = t.u.intern_type(Type::Sym(Some(prefix), wrap));
        let name = t.build().term_name(wrap);
        Ok(t.tpd.node(T::Select { qualifier: elem_tag, name }, at, Some(tpe), Some(wrap)))
    }

    /// `ClassTag.Unit`, `ClassTag.Any` or `ClassTag.AnyVal`, the member `special` of `ClassTag`'s
    /// companion `module`; refused for an alias of the class.
    fn special_tag(
        self,
        t: &mut Typer<'_>,
        arg: TypeId,
        (module, module_tpe): (SymbolId, TypeId),
        special: &str,
    ) -> Result<TNodeId, Refusal> {
        if !matches!(t.u.ty(arg), Type::Sym(..) | Type::TypeRef(..))
            || t.referenced(arg).is_none_or(|s| t.u.symbol(s).kind != Kind::Class)
        {
            return Err(OF_SPECIAL_ALIAS);
        }
        let member = t.resolve_full_name(&format!("scala.reflect.ClassTag$.{special}"), false);
        let member = member.ok_or(Refusal::gap("ClassTag member"))?;
        let qualifier = t.build().ident(module, module_tpe, self.at);
        Ok(t.build().select(qualifier, member, self.at))
    }

    /// `ClassTag.apply[arg](classOf[C])`, `C` the class `arg` erases to.
    fn applied_tag(
        self,
        t: &mut Typer<'_>,
        arg: TypeId,
        (module, module_tpe): (SymbolId, TypeId),
    ) -> Result<TNodeId, Refusal> {
        let at = self.at;
        let erased = erased_class_type(t, arg).ok_or(OF_NO_CLASS)?;
        let module_class = t.u.module_class(module).ok_or(NO_CLASS_TAG)?;
        let apply =
            t.u.decl(module_class, nme::APPLY)
                .unwrap_or_default()
                .into_iter()
                .find(|&d| t.u.symbol(d).kind == Kind::Def)
                .ok_or(NO_APPLY)?;
        let qualifier = t.build().ident(module, module_tpe, at);
        let select = t.build().select(qualifier, apply, at);
        let targ = t.type_tree(arg, at, false);
        let method = t.instantiated(select, &[arg])?;
        let fun = t.build().type_apply(select, &[targ], method, at);
        let result = t.u.method(method).ok_or(NO_APPLY)?.result;
        let class = t.resolve_full_name("java.lang.Class", true).ok_or(NO_CLASS_CLASS)?;
        let class_tpe = crate::defn::applied(t.u, class, vec![erased]);
        let literal = t.tpd.node(T::ClassLiteral { tpe: erased }, at, Some(class_tpe), None);
        Ok(t.build().apply(fun, &[literal], result, at))
    }
}

/// The name of the member of `ClassTag`'s companion that tags `dealiased`'s class: `Unit`, `Any`
/// or `AnyVal`; `None` for another class, an intersection, a union, or an applied alias.
fn special_class_name(t: &mut Typer<'_>, dealiased: TypeId) -> Option<&'static str> {
    let node = *t.u.ty(dealiased);
    let class = match node {
        Type::And(..) | Type::Or(..) => None,
        _ if t.is_opaque_ref(dealiased) => None,
        Type::Applied(tycon, _) if t.referenced(tycon).is_some_and(|s| t.u.symbol(s).kind != Kind::Class) => {
            None
        }
        _ => t.u.class_symbol(dealiased),
    };
    let b = t.u.defn();
    class.and_then(|c| match c {
        _ if c == t.defn.unit => Some("Unit"),
        _ if c == b.any => Some("Any"),
        _ if Some(c) == b.any_val => Some("AnyVal"),
        _ => None,
    })
}

/// The type argument of a class tag (dotty's `instArg`): an intersection or union of equal
/// sides reduced to one; an uninstantiated type variable instantiated to its lower bound, else
/// its upper bound, if that bound has no type variable on top, else fully defined; `None` for
/// one without bounds or that cannot be fully defined.
fn class_tag_arg(t: &mut Typer<'_>, arg: TypeId) -> Result<Option<TypeId>, Refusal> {
    for _ in 0..MAX_INSTANTIATIONS {
        let arg = t.zonk(arg);
        let dealiased = t.u.dealias(arg);
        let tpe = *t.u.ty(dealiased);
        let v = match tpe {
            Type::And(a, b) | Type::Or(a, b, _) if a == b => return class_tag_arg(t, a),
            Type::And(..) | Type::Or(..) if !t.open_vars(dealiased).is_empty() => {
                return Err(OF_OPEN_JUNCTION);
            }
            Type::Var(v) => v,
            _ => return Ok(Some(arg)),
        };
        let (lo, hi) = t.constraint.bounds(v);
        let nothing = t.u.defn().nothing;
        let (bound, from_below) = match lo != tasty::NOTHING && t.u.class_symbol(lo) != Some(nothing) {
            true => (lo, true),
            false if !t.is_exactly_any(hi) => (hi, false),
            false => return Ok(None),
        };
        if is_ground(&mut t.types(), bound) {
            t.instantiate_var(v, from_below)?;
        } else if t.fully_defined_as(arg, true).is_err() {
            return Ok(None);
        }
    }
    Err(OF_UNDETERMINED)
}

/// Whether `t` is no uninstantiated type variable, nor an intersection or union with one
/// (dotty's `isGroundConstr`).
fn is_ground(ty: &mut TypeOps<'_>, t: TypeId) -> bool {
    let t = ty.zonk(t);
    let t = ty.u.dealias(t);
    match *ty.u.ty(t) {
        Type::Var(_) => false,
        Type::And(a, b) | Type::Or(a, b, _) => is_ground(ty, a) && is_ground(ty, b),
        _ => true,
    }
}

/// Determines whether `t` is `Nothing` or `Null`, an intersection with such a side, or a union of
/// such sides.
fn is_bottom(u: &mut Universe, t: TypeId) -> bool {
    let t = u.dealias(t);
    match *u.ty(t) {
        Type::And(a, b) => is_bottom(u, a) || is_bottom(u, b),
        Type::Or(a, b, _) => is_bottom(u, a) && is_bottom(u, b),
        _ => {
            let b = u.defn();
            u.class_symbol(t).is_some_and(|c| c == b.nothing || c == b.null)
        }
    }
}
