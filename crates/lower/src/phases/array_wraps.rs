// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/transform/ElimRepeated.scala
//   compiler/src/dotty/tools/dotc/transform/SeqLiterals.scala
//! Arrays wrapped as Scala sequences by `ScalaRunTime.wrapXArray`: those passed to repeated
//! parameters, sequence literals and arrays ascribed a repeated type outside arguments.

use crate::{Lower, Result, unsupported};
use names::nme;
use syntax::ast::Span;
use tasty::{Binder, Kind, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// The classes without instances of their own at run time, wrapped generically.
const NOT_RUNTIME: [&str; 6] =
    ["scala.Any", "scala.AnyVal", "scala.Matchable", "scala.Nothing", "scala.Null", "scala.Singleton"];

/// `ScalaRunTime.wrapXArray(array)` for `t`, `array: <repeated>[T]` outside an argument, as an
/// inline method's parameter binds it.
pub fn repeated_array(l: &mut Lower, t: TNodeId) -> Result<Option<TNodeId>> {
    let Tree::Typed { expr, tpt } = *l.tpd.tree(t) else { return Ok(None) };
    let ascribed = l.tpd.tpe(tpt);
    if !l.u.is_class_named(ascribed, tasty::defn::REPEATED) || !is_array(l, expr) {
        return Ok(None);
    }
    let tpe = l.u.widen(l.tpd.tpe(expr));
    let elem = sequence_elem(l, tpe, ascribed);
    let span = l.tpd.span(t);
    wrap_array(l, expr, elem, ascribed, span).map(Some)
}

/// Determines whether sequence `t` is an array, also of an opaque type that stands for one, of an
/// intersection with one or of a type bounded by one (dotty's `derivesFrom(defn.ArrayClass)` after
/// `ElimOpaque`).
pub fn is_array(l: &mut Lower, t: TNodeId) -> bool {
    let widened = l.u.widen(l.tpd.tpe(t));
    derives_from_array(l, widened)
}

/// Determines whether type `t` derives from `Array`: a union if both its sides do, those of a
/// bottom type left out.
fn derives_from_array(l: &mut Lower, t: TypeId) -> bool {
    let t = l.u.dealias_opaque(t);
    let ty = *l.u.ty(t);
    match ty {
        Type::And(a, b) => derives_from_array(l, a) || derives_from_array(l, b),
        Type::Or(a, b, _) if l.u.is_bottom(a) => derives_from_array(l, b),
        Type::Or(a, b, _) if l.u.is_bottom(b) => derives_from_array(l, a),
        Type::Or(a, b, _) => derives_from_array(l, a) && derives_from_array(l, b),
        _ => {
            let array = l.u.class_ref(tasty::defn::ARRAY);
            let array = l.u.class_symbol(array).expect("class Array");
            l.u.base_type(t, array).is_some()
        }
    }
}

/// Determines the element type of a sequence or array of type `tpe` ascribed `<repeated>[T]`:
/// that of `tpe`, as `String` of a `List[String]` an inline method passes on as its
/// `CharSequence*` (dotty's `elemType`), `T` if `tpe` is not one instance of `Seq` or `Array`, as
/// `Seq[Int] | List[String]`.
pub fn sequence_elem(l: &mut Lower, tpe: TypeId, ascribed: TypeId) -> TypeId {
    let own = [tasty::defn::IMMUTABLE_SEQ, tasty::defn::ARRAY].into_iter().find_map(|name| {
        let class = l.u.class_ref(name);
        let class = l.u.class_symbol(class)?;
        l.u.base_type(tpe, class).filter(|&b| l.u.applied(b).is_some())
    });
    let (_, args) = l.u.applied(own.unwrap_or(ascribed)).expect("a sequence type");
    let elem = args[0];
    l.u.bounds(elem).map_or(elem, |(_, hi)| hi)
}

/// Sequence literal `t` of `elems` outside a repeated argument, of a Scala sequence type, made
/// its elements' array wrapped (dotty's `SeqLiterals`).
pub fn seq_value(l: &mut Lower, t: TNodeId, elems: typer::tpd::List, elemtpt: TNodeId) -> Result<()> {
    let Some(tpe) = l.tpd.get(t).tpe else { return Ok(()) };
    if l.u.is_class_named(tpe, tasty::defn::ARRAY) {
        return Ok(());
    }
    let elem = l.tpd.tpe(elemtpt);
    let array = array_of(l, elem);
    let seq = l.tpd.node(Tree::SeqLiteral { elems, elemtpt }, Span::NONE, Some(array), None);
    let wrapped = wrap_seq(l, seq, elem, tpe, l.tpd.span(t))?;
    l.tpd.get_mut(t).tree = l.tpd.tree(wrapped).clone();
    Ok(())
}

/// Array literal `seq` wrapped as `wrap_array` does, the array spanning its elements and the call
/// `span` (dotty's `SeqLiterals`, whose new `JavaSeqLiteral` takes the envelope of its elements).
pub fn wrap_seq(l: &mut Lower, seq: TNodeId, elem: TypeId, tpe: TypeId, span: Span) -> Result<TNodeId> {
    l.tpd.get_mut(seq).span = Span::NONE;
    l.positioned(seq);
    let wrapped = wrap_array(l, seq, elem, tpe, Span::NONE)?;
    l.positioned(wrapped);
    l.tpd.get_mut(wrapped).span = span;
    Ok(wrapped)
}

/// `ScalaRunTime.wrapXArray(array)` of type `tpe`, for elements of type `elem` (dotty's
/// `wrapArray`), at `span`.
pub fn wrap_array(l: &mut Lower, array: TNodeId, elem: TypeId, tpe: TypeId, span: Span) -> Result<TNodeId> {
    let wrap = wrapper(l, elem);
    let module = l.scala_run_time()?;
    let class = l.u.module_class(module).expect("ScalaRunTime's class");
    let Some(&wrap) = l.u.decls_named(class, &wrap).first() else {
        return unsupported(l.tpd.span(array), format!("ScalaRunTime.{wrap} missing from the library"));
    };
    let qual = l.ident(module, span);
    let fun = l.select(qual, wrap, span);
    Ok(l.apply(fun, &[array], tpe, span))
}

/// Determines the array type of a varargs forwarder's parameter for repeated `elem` of a method
/// with type parameters `bounds`, and the element type that chooses its wrapper, from `elem`'s
/// upper bound `U`: `Array[elem]` wrapped by `U` if `elem` is a primitive or a reference type,
/// else `Array[elem & Object]` wrapped by `U` if it is primitive, as `Object`s if `Object`
/// derives from `U`'s class, generically otherwise (dotty's `varargArrayType`, and `wrapArray`
/// of its element's bounds).
pub fn vararg_array(l: &mut Lower, elem: TypeId, bounds: &[(Binder, Vec<TypeId>)]) -> (TypeId, TypeId) {
    let object = l.u.class_ref(tasty::defn::OBJECT);
    let upper = l.u.upper_bound(elem, bounds);
    if l.u.erase(elem).is_primitive() || l.u.is_subtype(upper, object) {
        return (array_of(l, elem), upper);
    }

    let bounded = l.u.intern_type(Type::And(elem, object));
    let object_class = l.u.class_symbol(object).expect("class Object");
    let wraps_objects = l.u.class_symbol(upper).is_some_and(|c| l.u.derives_from(object_class, c));
    let wrapped = match l.u.erase(upper) {
        e if e.is_primitive() => upper,
        _ if wraps_objects => object,
        _ => bounded,
    };
    (array_of(l, bounded), wrapped)
}

pub fn array_of(l: &mut Lower, elem: TypeId) -> TypeId {
    let array = l.u.class_ref(tasty::defn::ARRAY);
    l.u.intern_applied(array, &[elem])
}

/// The `ScalaRunTime` method wrapping an array of `elem` (dotty's `wrapArrayMethodName`).
fn wrapper(l: &mut Lower, elem: TypeId) -> String {
    let Some(class) = element_class(l, elem) else {
        return nme::GENERIC_WRAP_ARRAY.into();
    };
    if l.u.is_primitive_value_class(class) {
        return format!("wrap{}Array", l.u.symbol(class).name);
    }
    let name = l.u.full_name(class);
    let object = l.u.class_ref(tasty::defn::OBJECT);
    let object = l.u.class_symbol(object).expect("class Object");
    let generic = !l.u.derives_from(class, object) || NOT_RUNTIME.contains(&name.as_str());
    if generic { nme::GENERIC_WRAP_ARRAY } else { nme::WRAP_REF_ARRAY }.into()
}

/// The class of element type `t` (dotty's `classSymbol`): its singleton types widened, of a match
/// type its bound's, of a refinement its parent's, of a union with `Nothing` the other part's, of
/// another union its join's, of an intersection the part's class that derives from the other's, of
/// an applied abstract type or class type parameter its upper bound's.
fn element_class(l: &mut Lower, t: TypeId) -> Option<SymbolId> {
    let t = l.u.widen(t);
    let t = l.u.dealias(t);
    match *l.u.ty(t) {
        Type::Or(a, b, _) => {
            let nothing = l.u.defn().nothing;
            let (ca, cb) = (element_class(l, a), element_class(l, b));
            if ca == Some(nothing) || cb == Some(nothing) {
                return if ca == Some(nothing) { cb } else { ca };
            }
            if ca.is_some() && ca == cb {
                return ca;
            }
            let joined = l.u.join(t).filter(|&j| !matches!(l.u.ty(j), Type::Or(..)))?;
            return element_class(l, joined);
        }
        Type::And(a, b) => {
            let (a, b) = (element_class(l, a)?, element_class(l, b)?);
            return match () {
                _ if l.u.derives_from(a, b) => Some(a),
                _ if l.u.derives_from(b, a) => Some(b),
                _ => None,
            };
        }
        Type::Match { bound, .. } | Type::Refined(bound, ..) | Type::Rec(_, bound) => {
            return element_class(l, bound);
        }
        _ => {}
    }
    if let Some((tycon, args)) = l.u.applied(t).map(|(tycon, args)| (tycon, args.to_vec()))
        && l.u.referenced(tycon).is_some_and(|s| l.u.symbol(s).kind != Kind::Class)
        && let Some(upper) = l.u.expand_upper(tycon, &args).filter(|&upper| upper != t)
    {
        return element_class(l, upper);
    }
    l.u.class_symbol(t).filter(|&c| l.u.symbol(c).kind == Kind::Class)
}
