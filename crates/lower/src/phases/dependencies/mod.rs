// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Dependencies.scala
//! dotty's `Dependencies` (`CollectDependencies`, `markFree`, `markCalled`, `computeFreeVars`):
//! the local values free in each local function, local class and local class constructor of a
//! unit, the owners in the order they first got one, each one's values in order. Field
//! initializers and statements of a class body count as its constructor's, as after
//! `Constructors`. Each lambda counts as called by its `$adapted` method, as after `Erasure`.

mod collect;
mod mark_free;

use super::class_calls::captured_value;
use super::explicit_outer::in_term;
use super::local_free::{is_term, original_owner};
use super::mixin::mixins;
use super::trait_lazies::needed_members;
use super::type_tests::primitive_conversion::drops_operand;
use super::walk::subtrees;
use crate::Lower;
use rustc_hash::FxHashMap;
use tasty::{Kind, SymbolId};
use typer::tpd::{Mark, TNodeId, Tree};

/// The free values of each owner, the owners in the order they first got one.
pub struct Dependencies {
    pub free: Vec<(SymbolId, Vec<SymbolId>)>,
    /// The innermost enclosing class each local class uses the values of (dotty's `logicOwner`).
    pub logic_owners: FxHashMap<SymbolId, SymbolId>,
    /// The number of owners `CollectDependencies` found, before `computeFreeVars`.
    pub traversed: usize,
    /// The index of each owner in `free`.
    free_at: FxHashMap<SymbolId, usize>,
    /// The index of each owner in the order they first got a value, `true` for the `$adapted`
    /// method of the lambda (the keys of dotty's `free`).
    order_at: FxHashMap<(SymbolId, bool), usize>,
}

impl Dependencies {
    /// The values free in `owner`, in order.
    pub fn of(&self, owner: SymbolId) -> &[SymbolId] {
        self.free_at.get(&owner).map_or(&[], |&i| &self.free[i].1)
    }

    /// Sorts `values` in the order of the values free in `owner` they are or stand for as the
    /// parameters of a constructor or a local trait's method, if all do.
    pub fn sort(&self, l: &Lower, owner: SymbolId, values: &mut [SymbolId]) {
        let order = self.of(owner);
        let at = |v: &SymbolId| order.iter().position(|&o| o == captured_value(l, *v));
        if values.iter().all(|v| at(v).is_some()) {
            values.sort_by_key(at);
        }
    }

    /// The index of `owner` among the owners and of `value` among its values.
    pub fn rank(&self, owner: SymbolId, value: SymbolId) -> Option<(usize, usize)> {
        let i = *self.order_at.get(&(owner, false))?;
        Some((i, self.of(owner).iter().position(|&v| v == value)?))
    }

    /// The index of the `$adapted` method of lambda `f` among the owners, and `j`.
    pub fn adapted_rank(&self, f: SymbolId, j: usize) -> Option<(usize, usize)> {
        Some((*self.order_at.get(&(f, true))?, j))
    }
}

struct Collect<'a, 'l> {
    l: &'a Lower<'l>,
    ctors: FxHashMap<SymbolId, SymbolId>,
    inits: FxHashMap<SymbolId, Vec<SymbolId>>,
    created: FxHashMap<TNodeId, SymbolId>,
    free: Vec<(SymbolId, Vec<SymbolId>)>,
    /// The index of each owner in `free`.
    free_at: FxHashMap<SymbolId, usize>,
    /// Each caller, `true` for the `$adapted` method of the lambda, and its callees.
    called: Vec<((SymbolId, bool), Vec<SymbolId>)>,
    /// The index of each caller but the `$adapted` methods in `called`.
    called_at: FxHashMap<SymbolId, usize>,
    logic_owners: FxHashMap<SymbolId, SymbolId>,
    order: Vec<(SymbolId, bool)>,
    /// The number of values of each lambda its `$adapted` method has.
    adapted: FxHashMap<SymbolId, usize>,
    changed: bool,
}

/// The dependencies of unit `root`.
pub fn dependencies(l: &mut Lower, root: TNodeId) -> Dependencies {
    let (mut ctors, mut created) = (FxHashMap::default(), FxHashMap::default());
    for t in subtrees(l.tpd, root) {
        if matches!(l.tpd.tree(t), Tree::TypeApply { .. }) && drops_operand(l, t) && !defines(l, t) {
            l.tpd.mark(t, Mark::DroppedOperand);
        }
        match *l.tpd.tree(t) {
            Tree::TypeDef { rhs, .. } => {
                let Tree::Template { constr, .. } = *l.tpd.tree(rhs) else { continue };
                if let (Some(c), Some(k)) = (l.tpd.sym(t), l.tpd.sym(constr)) {
                    ctors.insert(c, k);
                }
            }
            Tree::New { tpt } => {
                let tpe = l.tpd.tpe(tpt);
                created.extend(l.u.class_symbol(tpe).map(|c| (t, c)));
            }
            _ => {}
        }
    }
    let local_trait = |l: &Lower, m: SymbolId| l.u.is_trait(m) && (is_local(l, m) || in_term(l, m));
    let classes: Vec<SymbolId> =
        ctors.keys().copied().filter(|&c| !l.u.is_trait(c) && in_term(l, c)).collect();
    let traits: Vec<SymbolId> = ctors.keys().copied().filter(|&t| local_trait(l, t)).collect();
    super::trait_overrides::mark_overridden(l, &traits, &classes);
    let mut inits = FxHashMap::default();
    for class in classes {
        let traits: Vec<SymbolId> = mixins(l, class).into_iter().filter(|&m| local_trait(l, m)).collect();
        inits.insert(class, traits.iter().filter_map(|m| ctors.get(m).copied()).collect());
        let methods: Vec<SymbolId> = traits.into_iter().flat_map(|m| needed_members(l, class, m)).collect();
        if !methods.is_empty() {
            l.lifted.trait_forwards.insert(class, methods);
        }
    }
    let l: &Lower = l;
    let (free, called, order) = (Vec::new(), Vec::new(), Vec::new());
    let (logic_owners, adapted) = (FxHashMap::default(), FxHashMap::default());
    let (free_at, called_at) = (FxHashMap::default(), FxHashMap::default());
    let mut c = Collect {
        l,
        ctors,
        inits,
        created,
        free,
        free_at,
        called,
        called_at,
        logic_owners,
        order,
        adapted,
        changed: false,
    };
    c.visit(root, None);
    let traversed = c.order.len();
    c.compute_free_vars();
    let mut order_at = FxHashMap::default();
    c.order.iter().enumerate().for_each(|(i, &o)| _ = order_at.entry(o).or_insert(i));
    Dependencies { free: c.free, logic_owners: c.logic_owners, traversed, free_at: c.free_at, order_at }
}

/// Whether `s` is defined in a term, a method or class of a local trait, or is the constructor
/// of a local class (dotty's `isLocal`), before local classes were lifted.
pub fn is_local(l: &Lower, s: SymbolId) -> bool {
    let Some(owner) = original_owner(l, s) else { return false };
    let trait_member = l.u.is_trait(owner) && (l.u.symbol(s).kind == Kind::Def || l.u.is_class(s));
    is_term(l, owner) || (trait_member || l.u.is_constructor(s)) && is_local(l, owner)
}

impl Collect<'_, '_> {
    /// Marks the values of each callee free in its callers until none changes (dotty's
    /// `computeFreeVars`).
    fn compute_free_vars(&mut self) {
        loop {
            self.changed = false;
            for i in 0..self.called.len() {
                let ((caller, adapted), callees) = self.called[i].clone();
                for callee in callees {
                    let values = self.free_at.get(&callee).map(|&j| self.free[j].1.clone());
                    let values = values.unwrap_or_default();
                    if adapted {
                        self.adapt(caller, values.len());
                        continue;
                    }
                    for v in values {
                        self.mark_free(v, Some(caller));
                    }
                }
            }
            if !self.changed {
                return;
            }
        }
    }

    /// Gives the `$adapted` method of lambda `f` the first `n` values of `f`.
    fn adapt(&mut self, f: SymbolId, n: usize) {
        let had = self.adapted.get(&f).copied();
        if n == 0 || had.is_some_and(|h| h >= n) {
            return;
        }
        if had.is_none() {
            self.order.push((f, true));
        }
        self.adapted.insert(f, n);
        self.changed = true;
    }
}

/// Whether `t` holds a local definition, which lambda lifting may move out of it.
fn defines(l: &Lower, t: TNodeId) -> bool {
    let definition =
        |s| matches!(l.tpd.tree(s), Tree::DefDef { .. } | Tree::TypeDef { .. } | Tree::ValDef { .. });
    subtrees(l.tpd, t).into_iter().any(definition)
}
