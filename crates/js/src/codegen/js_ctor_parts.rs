// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The constructors of a non-native JS class split around the calls they make (dotty's
//! `genPrimaryJSClassCtor`, `genSecondaryJSClassCtor`).

use super::Gen;
use lower::Result;
use sjsir::{Position, Tree, TreeKind};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree as T};

/// The statements of a primary JS constructor around its super constructor call.
#[derive(Default)]
pub struct PrimaryParts {
    pub before: Vec<Tree>,
    pub super_call: Option<Tree>,
    pub after: Vec<Tree>,
}

/// A secondary constructor of a JS class split around its call of another constructor of the
/// class: its parameters, the statements before, the called constructor and its arguments, none
/// for a default one, the statements after, its position (dotty's `SplitSecondaryJSCtor`).
pub struct SecondaryCtor {
    pub sym: SymbolId,
    pub params: Vec<SymbolId>,
    pub before: Vec<Tree>,
    pub target: SymbolId,
    pub args: Vec<Option<Tree>>,
    pub after: Vec<Tree>,
    pub pos: Position,
}

impl Gen<'_, '_> {
    /// Splits primary constructor body `t` into `parts` (dotty's `genPrimaryJSClassCtor`): the
    /// super constructor call; after it, the statements following it and the assignments of a
    /// parameter to a field of `this`; the others before.
    pub fn split_primary(&mut self, t: TNodeId, parts: &mut PrimaryParts) -> Result<()> {
        match *self.l.tpd.tree(t) {
            T::Block { stats, expr } => {
                let stats = self.l.tpd.items(stats).to_vec();
                for &s in &stats {
                    self.split_primary(s, parts)?;
                }
                if self.l.tpd.span(expr) == self.l.tpd.span(t)
                    && matches!(self.l.tpd.tree(expr), T::Literal { .. })
                {
                    let at = self.pos(Span::at(self.l.tpd.span(t).end()));
                    let skip = Tree::new(TreeKind::Skip, at);
                    match parts.super_call {
                        Some(_) => parts.after.push(skip),
                        None => parts.before.push(skip),
                    }
                    return Ok(());
                }
                return self.split_primary(expr, parts);
            }
            T::Apply { fun, args } if self.is_constructor_on(fun, true) => {
                let m = self.l.tpd.sym(fun).expect("a constructor");
                let captures = self.capture_args(m);
                let args = self.l.tpd.items(args).iter().enumerate();
                let args: Vec<TNodeId> = args
                    .filter(|(i, _)| !captures.get(*i).copied().unwrap_or(false))
                    .map(|(_, &a)| a)
                    .collect();
                let pos = self.pos_of(t);
                let args = self.gen_js_args(m, &args, &pos)?;
                parts.super_call = Some(Tree::new(TreeKind::JsSuperConstructorCall(args), pos));
                return Ok(());
            }
            _ => {}
        }
        let field_init = match *self.l.tpd.tree(t) {
            T::Assign { lhs, rhs } => {
                matches!(self.l.tpd.tree(rhs), T::Ident { .. }) && self.is_this_field(lhs)
            }
            _ => false,
        };
        let stat = self.gen_stat(t)?;
        match parts.super_call.is_some() || field_init {
            true => parts.after.push(stat),
            false => parts.before.push(stat),
        }
        Ok(())
    }

    /// Splits secondary constructor `dd` around its call of another constructor of the class
    /// (dotty's `genSecondaryJSClassCtor`).
    pub fn split_secondary(&mut self, dd: TNodeId) -> Result<SecondaryCtor> {
        let sym = self.l.tpd.sym(dd).expect("a constructor's symbol");
        let params =
            self.term_params(dd).into_iter().map(|p| self.l.tpd.sym(p).expect("a parameter")).collect();
        let T::DefDef { rhs: Some(rhs), .. } = *self.l.tpd.tree(dd) else { unreachable!("a constructor") };
        let mut stats = Vec::new();
        self.flatten_blocks(rhs, &mut stats);
        let mut ctor = SecondaryCtor {
            sym,
            params,
            before: Vec::new(),
            target: sym,
            args: Vec::new(),
            after: Vec::new(),
            pos: self.pos_of(dd),
        };
        let mut called = false;
        for t in stats {
            if let T::Apply { fun, args } = *self.l.tpd.tree(t)
                && self.is_constructor_on(fun, false)
            {
                ctor.target = self.l.tpd.sym(fun).expect("a constructor");
                let args = self.l.tpd.items(args).to_vec();
                let defaults: Vec<bool> = args.iter().map(|&a| self.is_js_default_param_call(a)).collect();
                let given: Vec<TNodeId> =
                    args.into_iter().filter(|&a| !self.is_js_default_param_call(a)).collect();
                let mut given = self.gen_args(ctor.target, &given)?.into_iter();
                ctor.args = defaults.into_iter().map(|d| if d { None } else { given.next() }).collect();
                called = true;
                continue;
            }
            let stat = self.gen_stat(t)?;
            match called {
                true => ctor.after.push(stat),
                false => ctor.before.push(stat),
            }
        }
        Ok(ctor)
    }

    /// Collects the statements of `t` and of the blocks it nests into `out` (dotty's
    /// `flattenBlocks`).
    fn flatten_blocks(&self, t: TNodeId, out: &mut Vec<TNodeId>) {
        match *self.l.tpd.tree(t) {
            T::Block { stats, expr } => {
                for &s in self.l.tpd.items(stats) {
                    self.flatten_blocks(s, out);
                }
                self.flatten_blocks(expr, out);
            }
            _ => out.push(t),
        }
    }

    /// Tells whether `fun` is a class constructor selected on `super`, else on `this`.
    fn is_constructor_on(&self, fun: TNodeId, on_super: bool) -> bool {
        let T::Select { qualifier, .. } = *self.l.tpd.tree(fun) else { return false };
        let on = match self.l.tpd.tree(qualifier) {
            T::Super { .. } => on_super,
            T::This { .. } => !on_super,
            _ => false,
        };
        on && self.l.tpd.sym(fun).is_some_and(|m| self.is_class_constructor(m))
    }

    /// Tells whether `lhs` is a field of `this` (dotty's `isThisField`).
    fn is_this_field(&mut self, lhs: TNodeId) -> bool {
        match *self.l.tpd.tree(lhs) {
            T::Select { qualifier, .. } => {
                matches!(*self.l.tpd.tree(qualifier), T::This { .. })
                    && self.l.tpd.sym(qualifier) == self.class
            }
            T::Ident { .. } => {
                matches!(self.ident_prefix(lhs), Some(super::refs::Qualifier::This(c)) if Some(c) == self.class)
            }
            _ => false,
        }
    }
}
