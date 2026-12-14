// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! Typed trees made by the phases (dotty's `tpd` constructors).

use crate::Lower;
use crate::definitions::type_ref;
use syntax::ast::constant::Constant;
use syntax::ast::{Span, TName};
use tasty::{SymbolId, Type, TypeId};
use typer::tpd::{Build, TNodeId, Tree, constant_type_of};

impl Lower<'_> {
    /// The typer's tree builder. Its `()` and `null` literals, `this` and `return_` are the
    /// typer's forms; lower makes those with `unit_literal`, `null_literal`, `this` and
    /// `lazy_trees::return_`.
    pub fn build(&mut self) -> Build<'_> {
        let unit = self.u.defn().unit;
        Build::new(self.tpd, self.u, self.names, unit)
    }

    pub fn term_name(&mut self, s: &str) -> TName {
        TName { name: self.names.intern(s), is_type: false }
    }

    pub fn type_tree(&mut self, tpe: TypeId, span: Span) -> TNodeId {
        self.tpd.node(Tree::TypeTree { inferred: false }, span, Some(tpe), None)
    }

    /// A reference to `s` by its name.
    pub fn ident(&mut self, s: SymbolId, span: Span) -> TNodeId {
        let tpe = type_ref(self.u, s);
        self.build().ident(s, tpe, span)
    }

    /// Refers to local value `s` by its name without a prefix, also while a class still owns it.
    pub fn local_ident(&mut self, s: SymbolId, span: Span) -> TNodeId {
        let tpe = self.u.intern_type(Type::Sym(None, s));
        self.build().ident(s, tpe, span)
    }

    /// A reference to field `f` of its class: through the object if the class is a static
    /// object's, else through `this`; on Scala.js as dotty's `ref`: an identifier for the field
    /// of a class parameter or the enclosing instance, or of a static owner (`prefixIsElidable`),
    /// else through `this`.
    pub fn field_ref(&mut self, f: SymbolId, span: Span) -> TNodeId {
        let class = self.u.symbol(f).owner.expect("a field's class");
        if self.backend == crate::Backend::Js {
            let outer = self.outers.instances.get(&class).is_some_and(|i| i.field == Some(f));
            let param = (super::getters::is_param_accessor(self, f) || outer) && !self.u.is_trait(class);
            if param || self.u.is_static_owner(class) {
                return self.ident(f, span);
            }
            let this = self.this(class, span);
            return self.select(this, f, span);
        }
        let module = self.u.is_static_module(class).then(|| self.u.source_module(class)).flatten();
        let qual = match module {
            Some(m) => self.ident(m, span),
            None => self.this(class, span),
        };
        self.select(qual, f, span)
    }

    /// `new C`, of class `c`.
    pub fn new_(&mut self, c: SymbolId, span: Span) -> TNodeId {
        let tpe = type_ref(self.u, c);
        let tpt = self.type_tree(tpe, span);
        self.tpd.node(Tree::New { tpt }, span, Some(tpe), None)
    }

    /// `qual.m`, of member `m`.
    pub fn select(&mut self, qual: TNodeId, m: SymbolId, span: Span) -> TNodeId {
        self.build().select(qual, m, span)
    }

    pub fn apply(&mut self, fun: TNodeId, args: &[TNodeId], tpe: TypeId, span: Span) -> TNodeId {
        self.build().apply(fun, args, tpe, span)
    }

    /// `C.this`, of class `c`, its qualifier the name of `c` (dotty's `This(cls)`).
    pub fn this(&mut self, c: SymbolId, span: Span) -> TNodeId {
        let class = type_ref(self.u, c);
        let tpe = self.u.intern_type(Type::This(class));
        let name = TName { name: self.names.intern(&self.u.symbol(c).name), is_type: true };
        let qual = self.tpd.node(Tree::Ident { name }, span, Some(tpe), None);
        self.tpd.node(Tree::This { qual }, span, Some(tpe), Some(c))
    }

    /// `C.super`, of class `c`, with the type of its superclass `parent`.
    pub fn super_(&mut self, c: SymbolId, parent: TypeId, span: Span) -> TNodeId {
        let qual = self.this(c, span);
        let name = TName { name: self.names.intern(""), is_type: true };
        let mix = self.tpd.node(Tree::Ident { name }, Span::NONE, None, None);
        self.tpd.node(Tree::Super { qual, mix }, span, Some(parent), None)
    }

    /// `C.super[T]`, of class `c` and its trait `t`.
    pub fn super_mix(&mut self, c: SymbolId, t: SymbolId, span: Span) -> TNodeId {
        let qual = self.this(c, span);
        let name = self.u.symbol(t).name.clone();
        let name = TName { name: self.names.intern(&name), is_type: true };
        let mix = self.tpd.node(Tree::Ident { name }, span, None, None);
        let tpe = type_ref(self.u, t);
        self.tpd.node(Tree::Super { qual, mix }, span, Some(tpe), None)
    }

    /// Literal `value` of its constant type, also for `()` and `null`.
    fn constant(&mut self, value: Constant, span: Span) -> TNodeId {
        let tpe = constant_type_of(self.u, &value);
        self.tpd.node(Tree::Literal { value }, span, Some(tpe), None)
    }

    pub fn unit_literal(&mut self, span: Span) -> TNodeId {
        self.constant(Constant::Unit, span)
    }

    pub fn null_literal(&mut self, span: Span) -> TNodeId {
        self.constant(Constant::Null, span)
    }

    /// The definition of parameter `p`.
    pub fn param_def(&mut self, p: SymbolId, span: Span) -> TNodeId {
        let name = self.build().term_name(p);
        let info = self.u.info(p);
        let tpt = self.type_tree(info, span);
        self.tpd.node(Tree::ValDef { name, tpt, rhs: None }, span, Some(info), Some(p))
    }

    /// The definition of method `sym` with one clause of `params`.
    pub fn method_def(
        &mut self,
        sym: SymbolId,
        params: &[TNodeId],
        tpt: TNodeId,
        rhs: TNodeId,
        span: Span,
    ) -> TNodeId {
        let name = self.build().term_name(sym);
        let clause = self.tpd.list(params);
        let paramss = self.tpd.clauses(&[clause]);
        let info = self.u.info(sym);
        self.tpd.node(Tree::DefDef { name, paramss, tpt, rhs: Some(rhs) }, span, Some(info), Some(sym))
    }

    /// Makes node `to` a copy of node `from`.
    pub fn copy_node(&mut self, to: TNodeId, from: TNodeId) {
        let n = self.tpd.get(from);
        let (tree, span, tpe, sym) = (n.tree.clone(), n.span, n.tpe, n.sym);
        let node = self.tpd.get_mut(to);
        (node.tree, node.span, node.tpe, node.sym) = (tree, span, tpe, sym);
    }

    pub fn block(&mut self, stats: &[TNodeId], expr: TNodeId, span: Span) -> TNodeId {
        let stats = self.tpd.list(stats);
        self.build().block(stats, expr, span)
    }
}
