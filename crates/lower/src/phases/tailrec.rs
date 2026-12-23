// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TailRec.scala
//! dotty's `TailRec`: a method that cannot be overridden and calls itself in tail position
//! becomes a loop, `{ var p$tailLocal1 = p; while true do tailLabel1: { return rhs } }`, its
//! tail calls assignments of the variables and a jump to the label. `name_vars`, before
//! `lambda_lift`, makes local methods loops and names the variables of members, which the methods
//! and classes nested in them read and capture by value; `transform` makes the members loops
//! after `lambda_lift` and erasure.

use super::infinite_recursion;
use super::lazy_trees::{block, local, return_, val_def};
use super::local_free::{enclosing_class, is_term};
use super::tail_calls::TailCalls;
use super::walk::{children, subtrees};
use crate::Lower;
use crate::symbols::{has, is_effectively_final, is_static};
use names::{name_kinds, nme};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use syntax::diag::{ErrorMessageId, Message};
use tasty::defn::TAILREC;
use tasty::tags::{FIELDaccessor, STATIC};
use tasty::{Kind, SymbolId};
use typer::tpd::{Mark, TNodeId, Template, Tree, Walk, traverse_up};

/// The variables `TailRec` makes.
#[derive(Default)]
pub struct TailVars {
    /// Those named for members before `LambdaLift`, by parameter, and by method for the receiver.
    named: FxHashMap<SymbolId, SymbolId>,
    /// Those of local methods or named for members, which `LambdaLift` passes by value.
    pub by_value: FxHashSet<SymbolId>,
}

/// Makes the tail recursive methods of class definition `td` loops.
pub fn transform(l: &mut Lower, td: TNodeId) {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    let Some(Template { body, .. }) = l.tpd.class_template(td) else { return };
    for stat in l.tpd.items(body).to_vec() {
        if let Some(m) = l.tpd.sym(stat).filter(|&m| is_final(l, class, m)) {
            rewrite(l, stat, class, m, Mode { dry: false, mandatory: false });
        }
    }
}

/// Before `LambdaLift`, the methods under `root`, owned by `owner`, in dotty's order, inner ones
/// first: local tail recursive methods made loops, the variables of members' named.
pub fn name_vars(l: &mut Lower, root: TNodeId, owner: SymbolId) {
    let mut defs = Vec::new();
    let leave = &mut |l: &mut Lower, t, _| {
        if matches!(l.tpd.tree(t), Tree::DefDef { .. }) {
            defs.push(t);
        }
        std::ops::ControlFlow::Continue(())
    };
    traverse_up(l, root, owner, &mut |_, _, _| Walk::Children, leave);
    for t in defs {
        let Some(m) = l.tpd.sym(t) else { continue };
        let Some(o) = l.u.symbol(m).owner else { continue };
        let local = is_term(l, o);
        let class = enclosing_class(l, o);
        let mandatory = is_mandatory(l, m);
        let abstract_ = matches!(l.tpd.tree(t), Tree::DefDef { rhs: None, .. });
        if mandatory && abstract_ {
            not_applicable(l, t, m, "is abstract");
        } else if local || is_final(l, class, m) {
            let vars = rewrite(l, t, class, m, Mode { dry: !local, mandatory });
            if local {
                l.tail_vars.by_value.extend(vars);
            }
        } else if mandatory {
            not_applicable(l, t, m, "is neither private nor final so can be overridden");
        }
    }
}

/// Checks whether method `m` of `class` cannot be overridden, as one `MoveStatics` moved from its
/// object, which `TailRec` sees first in dotty.
fn is_final(l: &Lower, class: SymbolId, m: SymbolId) -> bool {
    is_effectively_final(l.u, class, m) || l.is_moved_static(m)
}

/// Checks whether `m` is `@tailrec`: of a value class's method, its extension method is (dotty's
/// `ExtensionMethods` moves the annotation).
fn is_mandatory(l: &Lower, m: SymbolId) -> bool {
    l.extension_of(m).is_none() && l.u.has_recorded_annotation(l.extended_method(m).unwrap_or(m), TAILREC)
}

/// How `rewrite` walks a method.
#[derive(Clone, Copy)]
struct Mode {
    /// Whether it only names the variables.
    dry: bool,
    /// Whether the method is `@tailrec` and its errors are reported.
    mandatory: bool,
}

/// Reports `@tailrec` method `m` defined by `def` as not made a loop for `reason` (dotty's
/// `TailrecNotApplicable`).
fn not_applicable(l: &mut Lower, def: TNodeId, m: SymbolId, reason: &str) {
    let text = format!("TailRec optimisation not applicable, method {} {reason}", l.u.symbol(m).name);
    let at = Span::at(l.tpd.span(def).point());
    l.report_error(at, Message::syntax(ErrorMessageId::TailrecNotApplicable, text).without_explanation());
}
const NO_RECURSIVE_CALLS: &str = "contains no recursive calls";

/// Makes method `m` of `class` defined by `stat` a loop if it calls itself in tail position; if
/// `mode.dry`, only names the variables it would make, which `rewrite` takes later, and makes the
/// methods nested in `m` read them; if `mode.mandatory`, reports why it cannot; the variables
/// made.
fn rewrite(l: &mut Lower, stat: TNodeId, class: SymbolId, m: SymbolId, mode: Mode) -> Vec<SymbolId> {
    let Tree::DefDef { name, paramss, tpt, rhs: Some(rhs) } = l.tpd.tree(stat).clone() else {
        return Vec::new();
    };
    if has(l.u, m, FIELDaccessor) || l.u.is_constructor(m) {
        if mode.mandatory {
            not_applicable(l, stat, m, NO_RECURSIVE_CALLS);
        }
        return Vec::new();
    }
    let dry = mode.dry;
    let params: Vec<_> = l.tpd.clause_items(paramss).iter().flat_map(|&c| l.tpd.items(c).to_vec()).collect();
    let params = params
        .into_iter()
        .filter(|&p| matches!(l.tpd.tree(p), Tree::ValDef { .. }))
        .filter_map(|p| l.tpd.sym(p))
        .collect();
    let mut calls = TailCalls::new(m, class, params);
    calls.dry = dry;
    calls.mandatory = mode.mandatory;
    calls.walk(l, rhs, true);
    if mode.mandatory && !calls.found {
        not_applicable(l, stat, m, NO_RECURSIVE_CALLS);
    }
    if dry {
        l.tail_vars.named.extend(calls.vars.iter().copied());
        l.tail_vars.named.extend(calls.this_var.map(|v| (m, v)));
        l.tail_vars.by_value.extend(calls.vars.iter().map(|&(_, v)| v).chain(calls.this_var));
        for def in nested_defs(l, rhs) {
            substitute(l, def, &calls);
        }
        return Vec::new();
    }
    let Some(label) = calls.label else { return Vec::new() };
    substitute(l, rhs, &calls);
    let vars: Vec<SymbolId> = calls.vars.iter().map(|&(_, v)| v).chain(calls.this_var).collect();
    infinite_recursion::check(l, stat, rhs, label, &vars);
    let mut defs = Vec::new();
    if let Some(v) = calls.this_var {
        let this = l.this(class, Span::NONE);
        defs.push(val_def(l, v, this));
    }
    for &(param, var) in &calls.vars {
        let read = l.ident(param, Span::NONE);
        defs.push(val_def(l, var, read));
    }
    let ret = return_(l, m, rhs);
    let unit = l.u.class_ref(tasty::defn::UNIT);
    let labeled = l.tpd.node(Tree::Labeled { expr: ret }, Span::NONE, Some(unit), Some(label));
    let body = l.positioned(labeled);
    let cond = l.boolean_literal(true);
    let local = l.u.symbol(m).owner.is_some_and(|o| is_term(l, o));
    let tpe = if local { tasty::NOTHING } else { unit };
    let looped = l.tpd.node(Tree::WhileDo { cond, body }, Span::NONE, Some(tpe), None);
    let looped = l.positioned(looped);
    l.tpd.mark(looped, Mark::EndlessLoop);
    let rhs = block(l, &defs, looped);
    l.tpd.get_mut(stat).tree = Tree::DefDef { name, paramss, tpt, rhs: Some(rhs) };
    vars
}

impl TailCalls {
    /// The label `tailLabelN` the tail calls jump to.
    pub fn label(&mut self, l: &mut Lower) -> SymbolId {
        if let Some(label) = self.label {
            return label;
        }
        let name = l.fresh_name(self.method, "tailLabel");
        let unit = l.u.class_ref(tasty::defn::UNIT);
        let label = local(l, self.method, &name, unit, false);
        self.label = Some(label);
        label
    }

    /// The variable `$this$tailLocalN` for the receiver.
    pub fn this_var(&mut self, l: &mut Lower) -> SymbolId {
        if let Some(v) = self.this_var {
            return v;
        }
        let v = l.tail_vars.named.remove(&self.method).unwrap_or_else(|| {
            let name = l.fresh_name(self.method, &name_kinds::tail_local(nme::SELF));
            let tpe = l.u.this_type(self.class);
            local(l, self.method, &name, tpe, true)
        });
        self.this_var = Some(v);
        v
    }

    /// The variable `p$tailLocalN` for parameter `param`, put first among `vars`.
    pub fn param_var(&mut self, l: &mut Lower, param: SymbolId) -> SymbolId {
        if let Some(&(_, v)) = self.vars.iter().find(|(p, _)| *p == param) {
            return v;
        }
        let info = l.u.info(param);
        let v = match l.tail_vars.named.remove(&param) {
            Some(v) => {
                l.u.set_info(v, info);
                v
            }
            None => {
                let name = l.fresh_name(param, &name_kinds::tail_local(&l.u.symbol(param).name));
                local(l, self.method, &name, info, true)
            }
        };
        self.vars.insert(0, (param, v));
        v
    }
}

/// The outermost method definitions under `t`.
fn nested_defs(l: &Lower, t: TNodeId) -> Vec<TNodeId> {
    let (mut out, mut todo): (_, Vec<_>) = (Vec::new(), children(l.tpd, t).into_iter().collect());
    while let Some(c) = todo.pop() {
        match l.tpd.tree(c) {
            Tree::DefDef { .. } => out.push(c),
            _ => todo.extend(children(l.tpd, c)),
        }
    }
    out
}

/// Makes the references under `t` to the rewritten parameters, and to `this` but under `super`,
/// read their variables.
fn substitute(l: &mut Lower, t: TNodeId, calls: &TailCalls) {
    let trees = subtrees(l.tpd, t);
    let under_super: FxHashSet<TNodeId> = trees
        .iter()
        .filter_map(|&s| match *l.tpd.tree(s) {
            Tree::Super { qual, .. } => Some(qual),
            _ => None,
        })
        .collect();
    let bases = l.u.linearization(calls.class);
    let parents: FxHashMap<TNodeId, TNodeId> =
        trees.iter().flat_map(|&p| children(l.tpd, p).into_iter().map(move |c| (c, p))).collect();
    for s in trees {
        let sym = l.tpd.sym(s);
        let span = l.tpd.span(s);
        let param_var = calls.vars.iter().find(|(p, _)| Some(*p) == sym).map(|&(_, v)| v);
        let new = match (l.tpd.tree(s), param_var, calls.this_var, sym) {
            (Tree::Ident { .. }, Some(v), _, _) => l.ident(v, span),
            (Tree::Ident { .. }, None, Some(v), Some(m)) if is_member(l, &bases, m) => {
                let this = l.ident(v, span);
                l.select(this, m, span)
            }
            (Tree::This { .. }, _, Some(v), _)
                if sym == Some(calls.class)
                    && !under_super.contains(&s)
                    && !parents.get(&s).is_some_and(|&p| selects_static(l, p)) =>
            {
                let span = parents.get(&s).and_then(|&p| l.after_siblings(p, s)).unwrap_or(span);
                l.ident(v, span)
            }
            _ => continue,
        };
        l.copy_node(s, new);
    }
}

/// Whether `t` selects a static member, as a lifted local method that reads no `this`; on
/// Scala.js also any lifted local method.
fn selects_static(l: &Lower, t: TNodeId) -> bool {
    let lifted = |m| has(l.u, m, STATIC) || l.backend == crate::Backend::Js && l.is_lifted(m);
    matches!(l.tpd.tree(t), Tree::Select { .. }) && l.tpd.sym(t).is_some_and(lifted)
}

/// Whether `s` is a member of a class of `bases` an identifier reaches through `this`.
fn is_member(l: &Lower, bases: &[SymbolId], s: SymbolId) -> bool {
    let sym = l.u.symbol(s);
    sym.owner.is_some_and(|o| bases.contains(&o))
        && matches!(sym.kind, Kind::Def | Kind::Val)
        && !l.u.is_module(s)
        && !is_static(l.u, s)
}
