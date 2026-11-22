// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Dependencies.scala
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala
//! The methods lifted from local functions of `@static` methods: on Scala.js, and on the JVM
//! those loading the object, `@static` members of the object, referred to through its `this`,
//! which `SelectStatic` keeps as a statement; on the JVM, the others not local to the method by
//! methods only stay in the object.

use super::lambda_lift::Function;
use super::walk::subtrees;
use crate::{Backend, Lower, Result, unsupported};
use syntax::ast::Span;
use tasty::{Kind, SymbolId};
use typer::tpd::TNodeId;

/// The object of the `@static` method local function `local` is in, and whether `local` is in
/// it by methods only (dotty's `isLocalToScalaStatic`).
fn enclosing_static(l: &Lower, local: SymbolId) -> Option<(SymbolId, bool)> {
    let owners = std::iter::successors(l.u.symbol(local).owner, |&o| l.u.symbol(o).owner);
    let terms: Vec<SymbolId> = owners.take_while(|&o| !l.u.is_class(o)).collect();
    let object = terms.iter().find_map(|o| l.moved_from.get(o).copied())?;
    let by_methods =
        terms.iter().take_while(|&&o| l.u.symbol(o).kind == Kind::Def).any(|o| l.moved_from.contains_key(o));
    Some((object, by_methods))
}

/// Makes method `m` lifted from local function `f` of an `@static` method an `@static` member
/// moved from that method's object: on Scala.js, and on the JVM if `f` loads the object's module.
pub fn mark(l: &mut Lower, m: SymbolId, f: &Function) {
    if l.backend != Backend::Js && !f.module {
        return;
    }
    let Some((object, _)) = enclosing_static(l, f.sym) else { return };
    let annotation =
        super::casts::class_named(l, tasty::defn::STATIC_ANNOT).expect("scala.annotation.static");
    l.u.annotate(m, annotation);
    l.moved_from.insert(m, object);
}

/// On the JVM, the object class that local function `local` of an `@static` method stays in when
/// it is not in that method by methods only, as a lambda in a local `val` (dotty's
/// `logicalOwner` before `MoveStatics`).
pub fn object_home(l: &Lower, local: SymbolId) -> Option<SymbolId> {
    if l.backend != Backend::Jvm {
        return None;
    }
    enclosing_static(l, local).filter(|&(_, by_methods)| !by_methods).map(|(object, _)| object)
}

/// On the JVM, marks the `functions` of `@static` methods that load their object's module, as
/// dotty's lifted functions using the object's `this` do: the local methods and the lambdas
/// referring to or enclosing one. Refuses those not in their method by methods only, as a local
/// method in a local `val`, which dotty lifts into instance methods of the object.
pub fn module_loads(l: &Lower, functions: &mut [Function]) -> Result<()> {
    if l.backend != Backend::Jvm {
        return Ok(());
    }
    let statics: Vec<usize> =
        (0..functions.len()).filter(|&i| enclosing_static(l, functions[i].sym).is_some()).collect();
    for &i in &statics {
        functions[i].module = !functions[i].is_anonymous(l);
    }
    let mut changed = true;
    while changed {
        changed = false;
        for &i in &statics {
            if functions[i].module {
                continue;
            }
            let uses = subtrees(l.tpd, functions[i].def).into_iter().filter_map(|t| l.tpd.sym(t));
            let loading: Vec<SymbolId> =
                statics.iter().filter(|&&j| functions[j].module).map(|&j| functions[j].sym).collect();
            if uses.into_iter().any(|s| loading.contains(&s)) {
                functions[i].module = true;
                changed = true;
            }
        }
    }
    for &i in &statics {
        if functions[i].module
            && enclosing_static(l, functions[i].sym).is_some_and(|(_, by_methods)| !by_methods)
        {
            return unsupported(
                l.tpd.span(functions[i].def),
                "local methods in local values of @static methods",
            );
        }
    }
    Ok(())
}

/// Refers to lifted static method `m` at `span`: through the `this` of the object `mark` made it
/// a member of, at the start of `span`, else by identifier.
pub fn reference(l: &mut Lower, m: SymbolId, span: Span) -> TNodeId {
    match l.moved_from.get(&m).copied() {
        Some(object) => {
            let this = l.this(object, span.start_pos());
            l.select(this, m, span)
        }
        None => l.ident(m, span),
    }
}
