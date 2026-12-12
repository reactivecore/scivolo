// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! Concrete classes with abstract members left unimplemented, which dotty's
//! `checkNoAbstractMembers` rejects.

use super::super::{Refusal, Typer};
use super::OverrideChecks;
use crate::defn::{EQUALS, PRODUCT};
use crate::symbols::Syms;
use names::{name_kinds, nme};
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use syntax::ast::flags as f;
use syntax::diag::{ErrorMessageId, Message, MessageId};
use syntax::source::Offset;
use tasty::tags::{ARTIFACT, CASE, ENUM, MUTABLE, PRIVATE, TRACKED};
use tasty::{Kind, SymbolId, Type, Universe};

/// The refusal text of a concrete class with an unimplemented member on Scala.js.
const UNIMPLEMENTED: &str = "concrete class with an unimplemented member";

impl OverrideChecks {
    /// Reports the class, which is concrete, at its name if it leaves abstract members
    /// unimplemented (`unimplemented`), with dotty's `ConcreteClassHasUnimplementedMethods`
    /// (E231): noted for `report_refchecks_errors`, or reported at once if `now`. On Scala.js the
    /// class is refused instead, after the errors of `PrepJSInterop`.
    pub fn report_unimplemented(&self, t: &mut Typer<'_>, expanded: bool, now: bool) {
        let missing = self.unimplemented(t, expanded);
        if missing.is_empty() {
            return;
        }
        if t.late.refusals.is_some() && t.checked_code.is_none() {
            return t.unsupported_after_prep(self.span, Refusal::gap(UNIMPLEMENTED));
        }
        let msg = unimplemented_message(t, self.cls, &missing);
        for point in error_points(t, self.cls, self.span) {
            let at = Span::new(point, point, point);
            match now {
                true => t.error_at(at, msg.clone()),
                false => t.refchecks_error(at, msg.clone()),
            }
        }
    }

    /// The abstract term members of the class, which is concrete, or of a base class that no
    /// concrete member of the class matches, as `f` in `trait A { def f: Int }; class B extends
    /// A`; one of those that match each other, and no setter of a variable whose getter is
    /// listed. Tracked members and those of javalib classes the JDK lacks (`SequencedCollection`
    /// under `-java-output-version 17`) do not count, nor those of Java classes where only TASTy
    /// is written (dotty's `hasJavaErasedOverriding` without an erasure phase). Once macro
    /// annotations `expanded`, the members a macro made count as concrete (dotty's
    /// `missingTermSymbols`, `lastOverrides`, `isDuplicateSetter`).
    pub fn unimplemented(&self, t: &mut Typer<'_>, expanded: bool) -> Vec<SymbolId> {
        let mut missing: Vec<SymbolId> = Vec::new();
        let bases = t.u.linearization(self.cls);
        let case = bases.iter().any(|&b| t.u.symbol(b).flags.has(CASE));
        let enum_ = bases.iter().any(|&b| t.u.symbol(b).flags.has(ENUM));
        for base in bases {
            let synthesized = match t.u.full_name(base).as_str() {
                PRODUCT | EQUALS => case,
                "scala.reflect.Enum" => enum_,
                _ => false,
            };
            let unchecked =
                t.u.is_tasty_only() && (t.u.is_java_defined(base) || t.u.jdk_class_of(base).is_some());
            if synthesized || unchecked || t.u.jdk_lacks_class(base) {
                continue;
            }
            for d in t.u.jdk_viewed_decls(base) {
                if self.is_missing(t, (base, d), expanded, &missing) {
                    missing.push(d);
                }
            }
        }
        missing
    }

    /// Whether abstract declaration `d` of `base` is unimplemented in the class and not listed
    /// in `missing` already, as `unimplemented` takes it.
    fn is_missing(
        &self,
        t: &mut Typer<'_>,
        (base, d): (SymbolId, SymbolId),
        expanded: bool,
        missing: &[SymbolId],
    ) -> bool {
        let (kind, name) = (t.u.symbol(d).kind, t.u.symbol(d).name.clone());
        let accessor = t.u.symbol(d).flags.has(ARTIFACT) && name.contains("$super$");
        let mixin = !t.syms.is_script(d) && (accessor || name.contains(name_kinds::TRAIT_SETTER_SEPARATOR));
        if !matches!(kind, Kind::Val | Kind::Def)
            || name == nme::CONSTRUCTOR
            || mixin
            || t.is_concrete(d)
            || t.u.symbol(d).flags.has(TRACKED)
            || expanded && is_made(&t.syms, t.u, d)
            || t.is_deferred_given(d)
        {
            return false;
        }
        if let Some(getter) = var_of_setter(t.u, base, d) {
            let listed = missing.iter().any(|&m| t.u.symbol(m).name == getter);
            let members = members_named(t, self.cls, &getter, &mut FxHashMap::default());
            if listed || members.into_iter().any(|m| t.u.symbol(m).flags.has(MUTABLE)) {
                return false;
            }
        }

        let site = t.u.intern_type(Type::This(self.site));
        let members = members_named(t, self.cls, &name, &mut FxHashMap::default());
        t.complete(d);
        let implemented = members.into_iter().any(|m| {
            t.complete(m);
            let concrete = t.is_concrete(m) || expanded && is_made(&t.syms, t.u, m);
            concrete && t.implements(site, m, d)
        });
        !implemented && !missing.iter().any(|&m| t.u.symbol(m).name == name && t.same_member(site, m, d))
    }
}

/// The positions to report class `cls`, defined at `span`, at (dotty's `classErrorPositions`):
/// the name of the enum case whose anonymous class it is, or of each simple case of the enum
/// for the anonymous class of `$new`, else `span`'s point.
fn error_points(t: &mut Typer<'_>, cls: SymbolId, span: Span) -> Vec<Offset> {
    let at = |t: &Typer<'_>, s: SymbolId| t.syms.def_trees.get(&s).map(|&tree| t.ast.span(tree).point());
    let fallback = vec![span.point()];
    let owner = t.u.symbol(cls).owner.filter(|_| t.u.symbol(cls).name == nme::ANON_CLASS);
    let Some(owner) = owner else { return fallback };
    let o = t.u.symbol(owner);
    if o.kind == Kind::Val && o.flags.has(CASE) {
        return at(t, owner).map_or(fallback, |p| vec![p]);
    }
    let new = o.name == nme::DOLLAR_NEW;
    let parent = t.u.parents(cls).first().copied().and_then(|p| t.u.class_symbol(p));
    let Some(e) = parent.filter(|_| new) else { return fallback };
    let mut points = Vec::new();
    for c in crate::sealed::enum_cases(t.u, e) {
        t.complete(c);
        let info = t.u.info(c);
        let simple =
            matches!(*t.u.ty(info), Type::Sym(..) | Type::TypeRef(..)) && t.u.class_symbol(info) == Some(e);
        if t.u.symbol(c).kind == Kind::Val && simple {
            points.extend(at(t, c));
        }
    }
    if points.is_empty() { fallback } else { points }
}

/// Dotty's `ConcreteClassHasUnimplementedMethods` for class `cls` and its `missing` members, as
/// `class B needs to be abstract, since def f: Int in trait A is not defined`.
fn unimplemented_message(t: &mut Typer<'_>, cls: SymbolId, missing: &[SymbolId]) -> Message {
    let anonymous = t.u.symbol(cls).name.starts_with(nme::ANON_CLASS);
    let prelude = if anonymous || t.u.is_module_class(cls) {
        "object creation impossible".to_owned()
    } else if t.syms.flags_of(cls).is(f::SYNTHETIC) {
        "instance cannot be created".to_owned()
    } else {
        format!("{} needs to be abstract", t.shown_class(cls))
    };
    let mut shown = Vec::new();
    for &m in missing {
        let owner = t.u.symbol(m).owner.map(|o| t.syms.described(t.u, o)).unwrap_or_default();
        shown.push((t.u.show_def(m), owner));
    }
    let text = match &shown[..] {
        [(def, owner)] => format!("{prelude}, since {def} in {owner} is not defined"),
        _ => {
            let listed: Vec<String> =
                shown.iter().map(|(def, owner)| format!("- {def} in {owner}")).collect();
            format!("{prelude}, since it has {} unimplemented members.\n\n{}", shown.len(), listed.join("\n"))
        }
    };
    let id = MessageId {
        code: ErrorMessageId::ConcreteClassHasUnimplementedMethods,
        kind: "Declaration",
        explained: false,
    };
    Message { text, id: Some(id) }
}

/// Whether `m` is a member a macro made in a class of the unit, which is concrete.
fn is_made(syms: &Syms, u: &Universe, m: SymbolId) -> bool {
    let owner = u.symbol(m).owner;
    !syms.flags.contains_key(&m) && owner.is_some_and(|o| syms.flags.contains_key(&o))
}

/// The name of the variable of class `c` whose setter `d`, a declaration of `c`, is.
fn var_of_setter(u: &Universe, c: SymbolId, d: SymbolId) -> Option<String> {
    let getter = u.symbol(d).name.strip_suffix("_=")?;
    let is_var = u.symbol(c).decls.iter().any(|&v| {
        let s = u.symbol(v);
        s.name == getter && matches!(s.kind, Kind::Val | Kind::Param) && s.flags.has(MUTABLE)
    });
    is_var.then(|| getter.to_owned())
}

/// The non-private term members of class `c` named `name`: its own, and those of its parents
/// that no own member matches (dotty's `nonPrivateMembersNamed`).
fn members_named(
    t: &mut Typer<'_>,
    c: SymbolId,
    name: &str,
    memo: &mut FxHashMap<SymbolId, Vec<SymbolId>>,
) -> Vec<SymbolId> {
    if let Some(found) = memo.get(&c) {
        return found.clone();
    }
    memo.insert(c, Vec::new());
    let own: Vec<SymbolId> = t.u.symbol(c).decls.clone();
    let own: Vec<SymbolId> = own
        .into_iter()
        .filter(|&d| {
            let s = t.u.symbol(d);
            s.name == name && s.kind.is_term() && !s.flags.has(PRIVATE)
        })
        .collect();
    own.iter().for_each(|&o| t.complete(o));
    let site = crate::defn::type_ref(t.u, c);
    let mut out = own.clone();
    for p in t.u.parents(c) {
        let Some(pc) = t.u.class_symbol(p) else { continue };
        for m in members_named(t, pc, name, memo) {
            if !out.contains(&m) && !own.iter().any(|&o| t.same_member(site, o, m)) {
                out.push(m);
            }
        }
    }
    memo.insert(c, out.clone());
    out
}
