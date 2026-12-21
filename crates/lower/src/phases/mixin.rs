// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Mixin.scala
//! dotty's `Mixin`: a trait's constructor becomes `$init$`, its values deferred accessors
//! (`trait_fields.rs`); a class gets the members its traits' values need and, for each concrete
//! method it inherits from a trait of the unit or the library, a forwarder calling that method
//! on `super`.

use super::function_classes::erased_linearization;
use super::mixin_forwarders::{forwarded, unneeded_local};
use super::trait_fields::{mixed_in, trait_defs};
use crate::definitions::specialized_applies;
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use names::name_kinds;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use tasty::tags::LAZY;
use tasty::{SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Template, Tree};

/// The members `Mixin` made in classes, each with the trait member it stands for.
#[derive(Default)]
pub struct MixinTables {
    /// The accessors of the traits' values, copies of the traits', without a position.
    pub accessors: FxHashMap<SymbolId, SymbolId>,
    /// The forwarders, but of methods of JDK traits.
    pub forwarders: FxHashMap<SymbolId, SymbolId>,
    /// The forwarders of methods of JDK traits.
    pub jdk_forwarders: FxHashMap<SymbolId, SymbolId>,
}

/// Whether member `s` has a body: in its TASTy for the library's, else unless deferred, the
/// accessor or method of a local trait also where another method computes it (`trait_bodies`).
pub fn has_body(l: &mut Lower, s: SymbolId) -> bool {
    match l.u.symbol(s).tree.is_some() {
        true => l.u.body(s).is_some(),
        false => !l.u.is_deferred(s) || l.lifted.trait_bodies.contains_key(&s),
    }
}

/// The methods of the unit's classes that have a body if `with_body`, else those without.
pub fn methods_with_body(l: &Lower, classes: &[TNodeId], with_body: bool) -> FxHashSet<SymbolId> {
    let mut out = FxHashSet::default();
    for &td in classes {
        let Some(Template { body, .. }) = l.tpd.class_template(td) else { continue };
        for &stat in l.tpd.items(body) {
            if let (Tree::DefDef { rhs, .. }, Some(s)) = (l.tpd.tree(stat), l.tpd.sym(stat))
                && rhs.is_some() == with_body
            {
                out.insert(s);
            }
        }
    }
    out
}

pub fn transform(l: &mut Lower, td: TNodeId) -> Result<()> {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    let span = l.tpd.span(td);
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else { return Ok(()) };
    if l.u.is_trait(class) {
        super::trait_params::strip_params(l, constr);
        super::accessor_names::expand_private(l, class);
        let stats = trait_defs(l, td);
        let body = l.tpd.list(&stats);
        l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
        return Ok(());
    }
    let at = if span.exists() { Span::at(span.point()) } else { span };
    let mut forwarders = Vec::new();
    let ctor = l.tpd.sym(constr).expect("a constructor's symbol");
    let (parents, mut args) = super::trait_params::split_parents(l, parents, ctor);
    for mixin in mixins(l, class) {
        let library = l.u.symbol(mixin).tree.is_some();
        if let Some(arity) = function_arity(l, mixin)
            && specialized_applies(l.u, arity).is_err()
        {
            return unsupported(span, "specialized functions");
        }
        let inits = !l.u.no_inits(mixin) || library && super::library_traits::has_class_inits(l, mixin);
        if library && inits {
            super::library_traits::prepare(l, mixin);
        }
        if l.u.is_pickled(mixin) {
            super::library_traits::prepare_scala2(l, mixin);
        }
        if !library || inits {
            forwarders.extend(mixed_in(l, class, mixin, args.remove(&mixin), span)?);
        }
        let methods = match super::dependencies::is_local(l, mixin) {
            true => local_forwarded(l, class, mixin),
            false => forwarded(l, class, mixin),
        };
        for meth in methods {
            forwarders.push(forwarder(l, class, mixin, meth, at)?);
        }
    }
    if forwarders.is_empty() {
        l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
        return Ok(());
    }
    let items = l.tpd.items(body).to_vec();
    let proxy = |t: &TNodeId| l.tpd.sym(*t).is_some_and(|s| l.lifted.proxies.iter().any(|p| p.field == s));
    let proxies = items.iter().take_while(|t| proxy(t)).count();
    let mut stats = items[..proxies].to_vec();
    stats.extend(forwarders);
    stats.extend_from_slice(&items[proxies..]);
    let body = l.tpd.list(&stats);
    l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
    l.recopy(template);
    Ok(())
}

/// The methods of local trait `mixin` that `class` gets forwarders to, decided before `LambdaLift`,
/// but those `unneeded_local` drops.
fn local_forwarded(l: &mut Lower, class: SymbolId, mixin: SymbolId) -> Vec<SymbolId> {
    let own = |&m: &SymbolId| l.u.symbol(m).owner == Some(mixin) && !has(l.u, m, LAZY);
    let decided: Vec<SymbolId> =
        l.lifted.trait_forwards.get(&class).into_iter().flatten().copied().filter(own).collect();
    decided.into_iter().filter(|&m| !unneeded_local(l, class, mixin, m)).collect()
}

/// The traits `class` mixes in but JS traits, from the last one linearized to the first.
pub fn mixins(l: &mut Lower, class: SymbolId) -> Vec<SymbolId> {
    let mut out = directly_inherited_traits(l, class);
    out.retain(|&b| !super::js_traits::is_js_trait(l, b));
    out
}

/// Lists the traits `class` mixes in, those before its superclass in its linearization, from the
/// last one linearized to the first (dotty's `directlyInheritedTraits`).
pub fn directly_inherited_traits(l: &mut Lower, class: SymbolId) -> Vec<SymbolId> {
    let linearization = erased_linearization(l, class);
    let first_parent = l.u.parents(class).first().and_then(|&p| l.u.class_symbol(p));
    let superclass = first_parent.filter(|&c| !l.u.is_trait(c));
    let mut out: Vec<SymbolId> = linearization[1..]
        .iter()
        .copied()
        .take_while(|&b| Some(b) != superclass && (superclass.is_some() || l.u.is_trait(b)))
        .filter(|&b| l.u.is_trait(b))
        .collect();
    out.reverse();
    out
}

/// N if `class` is `scala.FunctionN` with specialized `apply` methods.
pub fn function_arity(l: &Lower, class: SymbolId) -> Option<usize> {
    match l.u.full_name(class).as_str() {
        "scala.Function0" => Some(0),
        "scala.Function1" => Some(1),
        "scala.Function2" => Some(2),
        _ => None,
    }
}

/// `def m(params) = C.super[T].m(params)` in class `class` for method `meth` of trait `mixin`,
/// for a local trait's `meth` of its type before `LambdaLift`, calling the method that computes it
/// if `split` made one, passing first the fields of `class` holding the local values it takes.
fn forwarder(
    l: &mut Lower,
    class: SymbolId,
    mixin: SymbolId,
    meth: SymbolId,
    span: syntax::ast::Span,
) -> Result<TNodeId> {
    let info = l.lifted.trait_methods.get(&meth).map(|m| m.info_before);
    let info = info.unwrap_or_else(|| l.u.info(meth));
    let target = l.lifted.trait_bodies.get(&meth).copied().unwrap_or(meth);
    let mut all = super::local_traits::field_args(l, class, target, span)?;
    let jdk = is_jdk(l, mixin);
    let flags = l.u.symbol(meth).flags;
    let info = if jdk { l.u.jdk_info(meth).unwrap_or(info) } else { info };
    let info = if jdk { with_java_param_names(l, info) } else { info };
    let (sym, def) = l.method_like(class, meth, flags, info, span, |l, args, result| {
        let sup = l.super_mix(class, mixin, span);
        let fun = l.select(sup, target, span);
        all.extend_from_slice(args);
        l.apply(fun, &all, result, span)
    })?;
    if l.u.erasure_language(meth) == tasty::SourceLanguage::Java {
        l.u.set_bridge_language(sym, tasty::SourceLanguage::Java);
    }
    match jdk {
        true => l.mixin.jdk_forwarders.insert(sym, meth),
        false => {
            l.u.copy_annotations(meth, sym, tasty::defn::TAILREC);
            l.mixin.forwarders.insert(sym, meth)
        }
    };
    Ok(def)
}

/// Whether class `c` is in a JDK package, which dotty reads from Java class files: not one of
/// the unit's, nor javalib's when compiling javalib.
pub fn is_jdk(l: &Lower, c: SymbolId) -> bool {
    typer::protected_access::is_jdk(l.u, c)
}

/// The base classes of `class` that javalib gives JDK classes as parents and the JDK does not,
/// such as `scala.scalanative.runtime.Throwable`.
pub fn javalib_only_bases(l: &mut Lower, class: SymbolId) -> Vec<SymbolId> {
    let jdk_bases: Vec<SymbolId> = l.u.linearization(class).into_iter().filter(|&b| is_jdk(l, b)).collect();
    let mut out = Vec::new();
    for b in jdk_bases {
        for p in l.u.parents(b) {
            let Some(p) = l.u.class_symbol(p) else { continue };
            if l.u.full_name(p).starts_with("scala.scalanative.") && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// Type `info` of `member`, with Java's parameter names if a JDK class declares it.
pub fn java_named(l: &mut Lower, member: SymbolId, info: TypeId) -> TypeId {
    let owner = l.u.symbol(member).owner.expect("a member's owner");
    if is_jdk(l, owner) { with_java_param_names(l, info) } else { info }
}

/// Method type `info` of a JDK method with its parameters named as dotty names those of Java
/// class files: `x$0`, `x$1`, ...
pub fn with_java_param_names(l: &mut Lower, info: TypeId) -> TypeId {
    match *l.u.ty(info) {
        Type::Method { binder, params, result, implicit, contextual } => {
            let params: Vec<_> =
                l.u.params_of(params)
                    .to_vec()
                    .into_iter()
                    .enumerate()
                    .map(|(i, (_, t))| (l.u.intern_name(&name_kinds::synthetic_param(i)), t))
                    .collect();
            l.u.intern_method(binder, &params, result, implicit, contextual)
        }
        Type::Poly { binder, params, result } => {
            let result = with_java_param_names(l, result);
            l.u.intern_type(Type::Poly { binder, params, result })
        }
        _ => info,
    }
}
