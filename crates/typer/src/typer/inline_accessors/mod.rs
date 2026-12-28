// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/PrepareInlineable.scala
//   compiler/src/dotty/tools/dotc/transform/AccessProxies.scala

mod accessor_defs;
mod accessor_spans;
mod accessor_types;
mod forwarding;
mod passing;
mod passing_defs;
mod retained;
mod retyped;
mod rewire;

pub use retained::RETAINED_BODY;

use super::Typer;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{NodeId, Span};
use tasty::{SymbolId, Type};

/// Makes the body of one inline method inlineable (dotty's `PrepareInlineable.makeInlineable`):
/// the members it refers to that are not public where it expands, as `x` in
/// `class C { private var x = 0; inline def inc() = x += 1 }`, are reached through public
/// synthetic accessors of a class that sees them, `inline$x` and `inline$x_=`, or, if no class
/// around the method sees them, through accessors of the method's class that take the member's
/// receiver as their first parameter. Refuses private constructors, accessors in a class whose
/// body is typed already, members of generic base classes and accessed types it cannot rebuild.
pub struct MakeInlineable {
    /// The inline method whose body is made inlineable, or the member method whose quote is.
    meth: SymbolId,
    /// The context of the method's body.
    ctx: Ctx,
    /// Whether a quote is made inlineable, whose splices stay as they are.
    staged: bool,
}

/// The inline accessors of the unit: made while the bodies of inline methods are typed, typed
/// and appended to their classes' bodies once those are typed.
#[derive(Default)]
pub struct Accessors {
    /// Each accessor made, by its class and what it accesses.
    made: FxHashMap<(SymbolId, Access), SymbolId>,
    /// The definitions of the accessors still to type, by class.
    pending: FxHashMap<SymbolId, Vec<Pending>>,
    /// The type trees of accessors that refer to parameters of the accessed methods, with these.
    param_types: FxHashMap<NodeId, Vec<accessor_types::ParamName>>,
    /// The classes whose bodies are typed.
    closed: FxHashSet<SymbolId>,
    /// The selections of the accessed members from the receivers of passing accessors.
    receiver_selects: FxHashSet<NodeId>,
    /// Where the passing accessors made after the first of their name in a file are asked for.
    pub numbered: Vec<Span>,
}

/// The definition of an accessor still to type, the context to type it in, and what is passed if it
/// takes its member's receiver.
struct Pending {
    def: NodeId,
    ctx: Ctx,
    passing: Option<passing_defs::Passing>,
}

/// The member an accessor reaches, and whether it assigns it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Access {
    member: SymbolId,
    setter: bool,
}

impl Accessors {
    /// Whether `s` is one of the inline accessors made.
    fn is_accessor(&self, s: SymbolId) -> bool {
        self.made.values().any(|&a| a == s)
    }

    /// Whether selection `id` is that of the accessed member from the receiver of a passing
    /// accessor (dotty's `AccessProxies.accessorDef`).
    pub fn is_receiver_select(&self, id: NodeId) -> bool {
        self.receiver_selects.contains(&id)
    }
}

impl Typer<'_> {
    /// Class body `body` of `cls`, typed in `ctx`, with the body retainers of its retained inline
    /// methods and its inline accessors (dotty's `inlineExpansion`, `addAccessorDefs`).
    pub fn with_inline_members(&mut self, cls: SymbolId, body: Vec<TNodeId>, ctx: Ctx) -> Vec<TNodeId> {
        let mut body = retained::with_retainers(self, body, ctx);
        for Pending { def, ctx, passing } in self.accessors.pending.remove(&cls).unwrap_or_default() {
            let def = self.typed_stat(def, ctx);
            accessor_types::with_type_trees(&mut self.tpd, def);
            if let Some(passing) = passing {
                passing.finish(self, def);
            }
            body.push(def);
        }
        self.accessors.closed.insert(cls);
        body
    }

    /// Replaces in `t`, in the body of inline method `meth`, the references that need inline
    /// accessors by references to them, and the assignments to such variables by setter calls.
    pub fn make_inlineable(&mut self, t: TNodeId, meth: SymbolId, ctx: Ctx) {
        MakeInlineable { meth, ctx, staged: false }.run(self, t);
    }

    /// Replaces in quote body `body`, typed in `ctx` outside any quote and member inline method,
    /// the references outside its splices that need inline accessors by references to them, as
    /// `IsU.singleton` in `'{ IsU.singleton }` in a method of `object IsU` whose `singleton` is
    /// private; in a local inline method, the accessors are those of its enclosing member
    /// (dotty's `QuotesAndSplices.makeInlineable`).
    pub fn make_quote_inlineable(&mut self, body: TNodeId, ctx: Ctx) {
        let mut meth = ctx.owner;
        while let Some(o) = self.u.symbol(meth).owner.filter(|&o| !self.u.is_class(o)) {
            meth = o;
        }
        MakeInlineable { meth, ctx: ctx.with_owner(meth), staged: true }.run(self, body);
    }
}

impl MakeInlineable {
    /// Rewrites `tree` and its children; makes the accessor of a reference before those of its
    /// qualifier, rewires it after them.
    fn run(&self, t: &mut Typer<'_>, tree: TNodeId) {
        if self.staged && t.is_splice(tree) {
            return;
        }
        if let T::Assign { lhs, .. } = *t.tpd.tree(tree)
            && let Some(var) = t.tpd.sym(lhs)
            && t.needs_accessor_within(var, self.meth)
        {
            return self.assignment(t, tree, var);
        }
        let member = match *t.tpd.tree(tree) {
            T::TypeApply { fun, .. } => fun,
            _ => tree,
        };
        if let Some(sym) = t.tpd.sym(member)
            && t.needs_accessor_within(sym, self.meth)
            && self.pass_receiver(t, tree, sym)
        {
            return self.children(t, tree);
        }

        let before = t.tpd.get(tree).tpe;
        let parts = retyped::Parts::of(t, tree);
        let refused = !self.accessor_first(t, tree);
        self.children(t, tree);
        self.retype(t, tree, parts);
        if let T::Select { qualifier, .. } = *t.tpd.tree(tree)
            && let Some(tpe) = before
            && let Some((Some(_), m)) = t.u.sym_ref(tpe)
            && t.tpd.sym(qualifier).is_some_and(|s| t.accessors.is_accessor(s))
        {
            let accessor = t.tpd.sym(qualifier).expect("an accessor");
            t.complete(accessor);
            let mut prefix = t.u.info(accessor);
            if let Some(r) = t.u.by_name(prefix) {
                prefix = r;
            }
            t.tpd.get_mut(tree).tpe = Some(t.u.intern_type(Type::Sym(Some(prefix), m)));
        }
        if !refused
            && matches!(t.tpd.tree(tree), T::Ident { .. } | T::Select { .. })
            && let Some(sym) = t.tpd.sym(tree)
            && t.needs_accessor_within(sym, self.meth)
        {
            self.rewire(t, tree, sym);
        }
    }

    /// Rewrites the children of `tree`.
    fn children(&self, t: &mut Typer<'_>, tree: TNodeId) {
        for c in t.tpd.children(tree) {
            self.run(t, c);
        }
    }
}
