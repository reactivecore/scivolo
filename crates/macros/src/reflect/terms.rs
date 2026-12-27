// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The terms of `quotes.reflect`.

use super::decode::NO_ARGUMENTS;
use super::{Fallible, unsupported};
use crate::host::Host;
use syntax::ast::TName;
use tasty::{Kind, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree as T};

impl Host {
    pub fn underlying(&mut self, t: TNodeId) -> TNodeId {
        self.reflect().underlying(t)
    }

    pub fn underlying_argument(&mut self, t: TNodeId) -> TNodeId {
        self.reflect().underlying_argument(t)
    }

    /// The type of `t`, of its argument for a named argument without one; of an inline argument
    /// written as a path through packages, with them as references through the path.
    pub fn tpe(&mut self, mut t: TNodeId) -> Fallible<TypeId> {
        while let (None, T::NamedArg { arg, .. }) = (self.tpd.get(t).tpe, self.tpd.tree(t)) {
            t = *arg;
        }
        match (self.tpd.get(t).tpe, self.tpd.tree(t)) {
            (Some(tpe), _) => Ok(self.tpd.path_type(t).unwrap_or(tpe)),
            (None, &T::SeqLiteral { elemtpt, .. }) => {
                let seq = self.u.class_ref("scala.collection.immutable.Seq");
                let elem = self.tpd.tpe(elemtpt);
                Ok(self.u.intern_applied(seq, &[elem]))
            }
            _ => unsupported("the type of a tree without one"),
        }
    }

    pub fn is_expr_of(&mut self, t: TNodeId, of: TypeId) -> Fallible<bool> {
        let tpe = self.tpd.get(t).tpe.ok_or("isExprOf of a tree without a type")?;
        self.is_subtype(tpe, of)
    }

    pub fn type_tree(&mut self, t: TypeId) -> TNodeId {
        self.reflect().type_tree(t)
    }

    /// `Repeated` of all but the last of `trees`, the last the element type.
    pub fn repeated(&mut self, trees: Vec<TNodeId>) -> Fallible<TNodeId> {
        let (&elemtpt, elems) = trees.split_last().ok_or(NO_ARGUMENTS)?;
        Ok(self.reflect().repeated(elems, elemtpt))
    }

    pub fn ref_(&mut self, s: SymbolId) -> Fallible<TNodeId> {
        self.known(s)?;
        self.reflect().ref_(s)
    }

    /// `Closure(meth, None)` of reference `meth` to a method.
    pub fn closure_of(&mut self, meth: TNodeId) -> Fallible<TNodeId> {
        let s = self.tpd.sym(meth).ok_or("Closure.apply of a term without a symbol")?;
        self.reflect().closure_of(s)
    }

    pub fn ident_ref(&mut self, tpe: TypeId) -> Fallible<TNodeId> {
        let Some((prefix, s)) = self.u.sym_ref(tpe) else {
            return unsupported("Ident.apply of a reference the frontend did not resolve");
        };
        if let Some(p) = prefix
            && let Some(ps) = self.u.sym_of(p)
            && self.u.symbol(ps).kind.is_term()
            && !(self.u.is_module(ps) && self.u.is_static_symbol(ps))
            && self.u.symbol(ps).kind != tasty::Kind::Package
        {
            let qual = self.ident_ref(p)?;
            return self.reflect().select(qual, s);
        }
        let local = self.u.symbol(s).owner.is_some_and(|o| self.u.symbol(o).kind.is_term());
        if local {
            return self.reflect().local_ident(s);
        }
        match prefix {
            Some(p) if !self.u.is_static_symbol(s) => self.inherited_ref(p, s),
            _ => self.reflect().ref_(s),
        }
    }

    /// The reference to member `s` of a class, maybe an inherited one, through its prefix `p`: an
    /// identifier if `p` is a static object or its `this`, `C.this.s` if `p` is the `this` of
    /// class `C` (dotty's `tpd.ref`), else through the `this` of the class of `s`.
    fn inherited_ref(&mut self, p: TypeId, s: SymbolId) -> Fallible<TNodeId> {
        let object = self.u.sym_of(p).filter(|&o| self.u.is_module(o));
        let of_this = match *self.u.ty(p) {
            Type::This(c) => self.u.class_symbol(c),
            _ => None,
        };
        let span = self.expansion;
        match (object.or(of_this), of_this) {
            (Some(o), _) if self.u.is_static_symbol(o) && (object.is_some() || self.u.is_module_class(o)) => {
                let tpe = self.reflect().select_type(p, s);
                Ok(self.reflect().build()?.ident(s, tpe, span))
            }
            (_, Some(c)) => {
                let class = self.reflect().symbol_ref(c);
                let mut b = self.reflect();
                let mut b = b.build()?;
                let this = b.this(class, span);
                Ok(b.select(this, s, span))
            }
            _ => self.reflect().ref_(s),
        }
    }

    pub fn select_unique(&mut self, qual: TNodeId, name: String) -> Fallible<TNodeId> {
        let tpe = self.tpd.tpe(qual);
        self.known_parts(tpe)?;
        let terms: Vec<_> = match self.package_of_type(tpe) {
            Some(p) => self.package_members(p, &name, false)?,
            None => {
                let found = self.u.member_of_type(tpe, &name);
                found.into_iter().filter(|&s| self.u.symbol(s).kind.is_term()).collect()
            }
        };
        let [m] = terms[..] else { return unsupported("Select.unique of no or an overloaded member") };
        self.known(m)?;
        self.reflect().select(qual, m)
    }

    /// `Select(qual, s)`, of the member of `qual`'s type that `s` stands for (`member_on_receiver`).
    pub fn select(&mut self, qual: TNodeId, s: SymbolId) -> Fallible<TNodeId> {
        let prefix = self.tpd.tpe(qual);
        self.known_parts(prefix)?;
        let member = self.member_on_receiver(prefix, s)?;
        self.known(member)?;
        self.reflect().select(qual, member)
    }

    pub fn applied_to_types(&mut self, fun: TNodeId, targs: Vec<TypeId>) -> Fallible<TNodeId> {
        self.reflect().applied_to_types(fun, &targs)
    }

    pub fn match_(&mut self, selector: TNodeId, cases: Vec<TNodeId>) -> TNodeId {
        self.reflect().match_(selector, &cases)
    }

    pub fn apply(&mut self, fun: TNodeId, args: Vec<TNodeId>) -> Fallible<TNodeId> {
        self.reflect().apply(fun, &args)
    }

    pub fn typed(&mut self, expr: TNodeId, tpts: Vec<TNodeId>) -> Fallible<TNodeId> {
        let &[tpt] = &tpts[..] else { return unsupported("Typed.apply without its type tree") };
        Ok(self.reflect().typed(expr, tpt))
    }

    pub fn case_def(&mut self, pat: TNodeId, guard: Option<TNodeId>, body: TNodeId) -> TNodeId {
        self.reflect().case_def(pat, guard, body)
    }

    /// `Return(expr, from)`; refused if `from` is no method, which dotty crashes on.
    pub fn return_(&mut self, expr: TNodeId, from: SymbolId) -> Fallible<TNodeId> {
        match self.u.symbol(from).kind {
            Kind::Def => self.reflect().return_(expr, from),
            _ => unsupported("Return.apply from a symbol that is no method"),
        }
    }

    pub fn wildcard(&mut self) -> TNodeId {
        self.reflect().wildcard()
    }

    pub fn assign(&mut self, lhs: TNodeId, rhs: TNodeId) -> TNodeId {
        let unit = self.u.class_ref("scala.Unit");
        self.tpd.node(T::Assign { lhs, rhs }, self.expansion, Some(unit), None)
    }

    pub fn named_arg(&mut self, arg: TNodeId, name: String) -> TNodeId {
        let name = TName { name: self.names.intern(&name), is_type: false };
        let tpe = self.tpd.get(arg).tpe;
        self.tpd.node(T::NamedArg { name, arg }, self.expansion, tpe, None)
    }

    /// The definition of a value named `name` of `rhs` with `flags`, owned by `owner` (the
    /// splice's for the macro's own), and a reference to it; refused for an owner not a term.
    pub fn let_(
        &mut self,
        owner: SymbolId,
        rhs: TNodeId,
        flags: u64,
        name: String,
    ) -> Fallible<[TNodeId; 2]> {
        let owner = if owner == self.macro_owner() { self.owner } else { owner };
        if owner != self.owner && !self.u.symbol(owner).kind.is_term() {
            return unsupported("ValDef.let of an owner not a term");
        }
        let (vdef, r) = self.reflect().let_(owner, &name, rhs, flags)?;
        Ok([vdef, r])
    }

    /// `t` beta-reduced; `None` if it does not reduce.
    pub fn beta_reduce(&mut self, t: TNodeId) -> Fallible<Option<TNodeId>> {
        let owner = self.owner;
        self.reflect().beta_reduce(t, owner)
    }

    /// `Block` of the first of `trees` as its expression and the others as its statements.
    pub fn block(&mut self, trees: Vec<TNodeId>) -> Fallible<TNodeId> {
        let (&expr, stats) = trees.split_first().ok_or("Block.apply without its expression")?;
        self.reflect().block(stats, expr)
    }
}
