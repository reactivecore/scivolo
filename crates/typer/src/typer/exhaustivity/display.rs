// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! Counterexamples as patterns (dotty's `flatten` and `display`).

use super::space::{Prod, Space};
use super::{Exhaustivity, Res};
use crate::defn::type_ref;
use crate::typer::Typer;
use names::{nme, tpnme};
use tasty::tags::CASEaccessor;
use tasty::{Kind, SymbolId, Type, TypeId};

/// The class of non-empty lists, whose values show as `List(_, _*)`.
const CONS: &str = "scala.collection.immutable.::";
/// The class of lists.
const LIST: &str = "scala.collection.immutable.List";

impl Exhaustivity {
    /// Splits space `s` into spaces without unions, for counterexamples (dotty's `flatten`): a
    /// union into its operands, an extractor pattern into one per combination of its arguments'
    /// parts, as `Some(A | B)` into `Some(A)` and `Some(B)`. Refuses past the step budget.
    pub fn flatten(&mut self, s: &Space) -> Res<Vec<Space>> {
        self.step()?;
        Ok(match s {
            Space::Or(ss) => {
                let mut out = Vec::new();
                for s in ss {
                    out.extend(self.flatten(s)?);
                }
                out
            }
            Space::Prod(p) => {
                let mut combos: Vec<Vec<Space>> = vec![Vec::new()];
                for a in &p.args {
                    let flat = self.flatten(a)?;
                    let mut next = Vec::new();
                    for c in &combos {
                        for f in &flat {
                            self.step()?;
                            let mut c = c.clone();
                            c.push(f.clone());
                            next.push(c);
                        }
                    }
                    combos = next;
                }
                combos.into_iter().map(|args| Space::Prod(Prod { tpe: p.tpe, fun: p.fun, args })).collect()
            }
            s => vec![s.clone()],
        })
    }
}

/// Shows space `s` as a pattern of the values it has, `_` for any value, as `Some(_)`, `B`,
/// `(true, _)`, `_: D1` or `List(_, _*)`; `flat` inside an element list of `List(…)`.
pub fn display(t: &mut Typer<'_>, s: &Space, flat: bool) -> String {
    match s {
        Space::Empty => "empty".into(),
        &Space::Typ(tp, decomposed) => display_type(t, tp, decomposed, flat),
        Space::Prod(p) => {
            let cls = t.u.class_symbol(p.tpe);
            let args =
                |t: &mut Typer<'_>, flat| p.args.iter().map(|a| display(t, a, flat)).collect::<Vec<_>>();
            if cls.is_some_and(|c| is_tuple(t, c)) {
                return format!("({})", args(t, false).join(", "));
            }
            if cls.is_some_and(|c| t.u.has_full_name(c, CONS)) {
                let body: Vec<String> = args(t, true).into_iter().filter(|a| !a.is_empty()).collect();
                return if flat { body.join(", ") } else { format!("List({})", body.join(", ")) };
            }
            let owner = t.u.symbol(p.fun.sym).owner;
            let module = owner.map(|o| t.u.source_module(o).unwrap_or(o));
            let name = module.map_or_else(String::new, |m| {
                let r = type_ref(t.u, m);
                let name = shown(t, r);
                name.strip_suffix(".type").map_or(name.clone(), str::to_owned)
            });
            format!("{name}({})", args(t, false).join(", "))
        }
        Space::Or(ss) => ss.iter().map(|s| display(t, s, flat)).collect::<Vec<_>>().join(" | "),
    }
}

/// Shows type space `tp`, `decomposed` or not.
fn display_type(t: &mut Typer<'_>, tp: TypeId, decomposed: bool, flat: bool) -> String {
    if matches!(t.u.ty(tp), Type::Constant(..) | Type::Str(_)) {
        return t.u.show_user(tp);
    }
    if t.is_term_ref(tp) {
        let Some((_, s)) = t.u.sym_ref(tp) else { return shown(t, tp) };
        let nil = t.u.symbol(s).name == tpnme::NIL;
        return if flat && nil { String::new() } else { t.u.symbol(s).name.clone() };
    }
    let Some(cls) = t.u.class_symbol(tp) else { return format!("_: {}", shown(t, tp)) };
    if is_tuple(t, cls) {
        let n = t.u.type_params(cls).len();
        return format!("({})", vec!["_"; n].join(", "));
    }
    if t.u.has_full_name(cls, LIST) {
        return if flat { "_*" } else { "_: List" }.into();
    }
    if t.u.has_full_name(cls, CONS) {
        return if flat { "_, _*" } else { "List(_, _*)" }.into();
    }
    if t.u.symbol(cls).is_case() && !has_custom_unapply(t, cls) {
        let r = type_ref(t.u, cls);
        let name = shown(t, r);
        return format!("{name}({})", vec!["_"; case_fields(t, cls)].join(", "));
    }
    if !decomposed {
        return "_".into();
    }
    format!("_: {}", shown(t, tp))
}

/// Shows type `tp` as dotty's messages do.
fn shown(t: &mut Typer<'_>, tp: TypeId) -> String {
    t.u.show_user(tp)
}

/// Whether `cls` is one of the classes `Tuple1` to `Tuple22`.
fn is_tuple(t: &mut Typer<'_>, cls: SymbolId) -> bool {
    let name = t.u.full_name(cls);
    name.strip_prefix("scala.Tuple").is_some_and(|n| n.parse::<u8>().is_ok())
}

/// Whether the companion of case class `cls` defines an `unapply` or `unapplySeq` of its own.
fn has_custom_unapply(t: &mut Typer<'_>, cls: SymbolId) -> bool {
    let Some(module) = t.u.companion_module(cls) else { return false };
    let Some(module_class) = t.u.module_class(module) else { return false };
    [nme::UNAPPLY, nme::UNAPPLY_SEQ].into_iter().any(|n| {
        let found = t.u.decls_named(module_class, n);
        found.into_iter().any(|s| !t.u.symbol(s).is_synthetic())
    })
}

/// The number of fields of the first parameter list of case class `cls`.
fn case_fields(t: &mut Typer<'_>, cls: SymbolId) -> usize {
    t.complete(cls);
    let decls = t.u.decls(cls).unwrap_or_default();
    let u = &*t.u;
    let field = |d: &SymbolId| {
        matches!(u.symbol(*d).kind, Kind::Val | Kind::Param) && u.symbol(*d).flags.has(CASEaccessor)
    };
    decls.iter().filter(|d| field(d)).count()
}
