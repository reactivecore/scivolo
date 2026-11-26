// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Statements and expressions (dotty's `genStatOrExpr`).

use super::encode::type_ref;
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{LabelName, Tree, TreeKind, Type, Utf16String};
use syntax::ast::constant::Constant;
use tasty::SymbolId;
use tasty::tags::MUTABLE;
use typer::tpd::{TNodeId, Tree as T};

impl Gen<'_, '_> {
    /// Generates `t` as a statement (dotty's `genStat`).
    pub fn gen_stat(&mut self, t: TNodeId) -> Result<Tree> {
        let tree = self.gen_stat_or_expr(t, true)?;
        Ok(expr_to_stat(tree))
    }

    /// Generates `t` as an expression (dotty's `genExpr`).
    pub fn gen_expr(&mut self, t: TNodeId) -> Result<Tree> {
        self.gen_stat_or_expr(t, false)
    }

    /// Generates `t` as a statement if `stat`, else as an expression.
    pub fn gen_stat_or_expr(&mut self, t: TNodeId, stat: bool) -> Result<Tree> {
        let pos = self.pos_of(t);
        let sym = self.l.tpd.sym(t);
        let kind = match self.l.tpd.tree(t).clone() {
            T::ValDef { rhs, .. } => {
                let s = sym.expect("a value's symbol");
                if rhs.is_some_and(|r| self.is_js_default_param_call(r)) {
                    self.undefined_default_params.insert(s);
                    return Ok(Tree::new(TreeKind::Skip, pos));
                }
                let rhs = match rhs {
                    Some(rhs) => self.gen_expr(rhs)?,
                    None => return unsupported(self.l.tpd.span(t), "a local value without initializer"),
                };
                let name = self.local_ident(s, &pos)?;
                let original_name = self.original_local_name(s);
                let erased = self.symbol_erasure(s);
                let vtpe = self.ir_type(&erased)?;
                let mutable = self.l.u.symbol(s).flags.has(MUTABLE) || self.l.is_local_lazy_holder(s);
                TreeKind::VarDef { name, original_name, vtpe, mutable, rhs: Box::new(rhs) }
            }
            T::If { cond, thenp, elsep, .. } => {
                let tpe = if stat { Type::Void } else { self.tree_type(t)? };
                let cond = Box::new(self.gen_expr(cond)?);
                let thenp = Box::new(self.gen_stat_or_expr(thenp, stat)?);
                let elsep = Box::new(self.gen_stat_or_expr(elsep, stat)?);
                TreeKind::If { cond, thenp, elsep, tpe }
            }
            T::Labeled { expr } => {
                let label = self.label_name(sym.expect("a label"))?;
                let tpe = self.tree_type(t)?;
                TreeKind::Labeled { label, tpe, body: Box::new(self.gen_stat_or_expr(expr, stat)?) }
            }
            T::Return { expr, from } => {
                let from = self.l.tpd.sym(from).expect("a returned-from symbol");
                let label = match self.is_label(from) {
                    true => self.label_name(from)?,
                    false => ir(LabelName::new(self.locals.return_label()))?,
                };
                let expr = match self.tree_type(expr)? {
                    Type::Void => self.gen_stat(expr)?,
                    _ => self.gen_expr(expr)?,
                };
                TreeKind::Return { expr: Box::new(expr), label }
            }
            T::WhileDo { cond, body } => {
                let cond = match self.l.is_endless_loop(t) {
                    true => Tree::new(TreeKind::BooleanLiteral(true), pos.clone()),
                    false => self.gen_expr(cond)?,
                };
                TreeKind::While { cond: Box::new(cond), body: Box::new(self.gen_stat(body)?) }
            }
            T::Apply { .. } => return self.gen_apply(t, stat),
            T::TypeApply { .. } => return self.gen_type_apply(t),
            T::This { .. } => {
                let c = sym.expect("a class");
                return match self.l.u.is_module_class(c) && Some(c) != self.class {
                    true => self.load_module(c, pos),
                    false => Ok(self.gen_this(pos)),
                };
            }
            T::Select { qualifier, .. } => return self.gen_select(t, qualifier, pos),
            T::Ident { .. } => return self.gen_ident(t),
            T::Literal { value } => literal(&value),
            T::ClassLiteral { tpe } => {
                let erased = self.l.u.erase_boxed(tpe);
                TreeKind::ClassOf(type_ref(&erased)?)
            }
            T::Block { stats, expr } => {
                let mut out = Vec::new();
                for s in self.l.tpd.items(stats).to_vec() {
                    if !lower::is_pure_statement(self.l, s) {
                        out.push(self.gen_stat(s)?);
                    }
                }
                out.push(self.gen_stat_or_expr(expr, stat)?);
                return Ok(Tree::block(out, pos));
            }
            T::Typed { expr, .. } if matches!(self.l.tpd.tree(expr), T::Super { .. }) => {
                return Ok(self.gen_this(pos));
            }
            T::Typed { expr, .. } => return self.gen_expr(expr),
            T::Assign { lhs, rhs } => return self.gen_assign(lhs, rhs, pos),
            T::SeqLiteral { elems, .. } => {
                let Type::Array { type_ref, .. } = self.tree_type(t)? else {
                    return unsupported(self.l.tpd.span(t), "a sequence literal that is no array");
                };
                let mut out = Vec::new();
                for e in self.l.tpd.items(elems).to_vec() {
                    out.push(self.gen_expr(e)?);
                }
                TreeKind::ArrayValue { type_ref, elems: out }
            }
            T::Closure { .. } => return self.gen_closure(t),
            T::Match { .. } => return self.gen_match(t, stat),
            T::Try { .. } => return self.gen_try(t, stat),
            tree => {
                let what = format!("{} on Scala.js", typer::tpd::print::class_name(&tree));
                return unsupported(self.l.tpd.span(t), what);
            }
        };
        Ok(Tree::new(kind, pos))
    }

    /// Converts the erased type of `t` to an IR type (dotty's `toIRType(tree.tpe)`).
    pub fn tree_type(&mut self, t: TNodeId) -> Result<Type> {
        let erased = lower::erased_type(self.l, t);
        self.ir_type(&erased)
    }

    fn is_label(&self, s: SymbolId) -> bool {
        self.l.u.symbol(s).kind != tasty::Kind::Def
    }

    fn label_name(&mut self, s: SymbolId) -> Result<LabelName> {
        let name = self.l.u.symbol(s).name.clone();
        ir(LabelName::new(self.locals.of_label(s, &name)))
    }
}

/// Drops the pure expressions a statement leaves (dotty's `exprToStat`).
pub fn expr_to_stat(tree: Tree) -> Tree {
    match tree.kind {
        TreeKind::Block(mut stats) => {
            let last = stats.pop().expect("a block's statements");
            stats.push(expr_to_stat(last));
            Tree::block(stats, tree.pos)
        }
        k if is_literal_or_var_ref(&k) => Tree::skip(tree.pos),
        kind => Tree::new(kind, tree.pos),
    }
}

fn is_literal_or_var_ref(k: &TreeKind) -> bool {
    use TreeKind::*;
    matches!(
        k,
        VarRef { .. }
            | Undefined
            | Null
            | BooleanLiteral(_)
            | CharLiteral(_)
            | ByteLiteral(_)
            | ShortLiteral(_)
            | IntLiteral(_)
            | LongLiteral(_)
            | FloatLiteral(_)
            | DoubleLiteral(_)
            | StringLiteral(_)
            | ClassOf(_)
    )
}

/// Converts constant `value` (a `Literal`).
fn literal(value: &Constant) -> TreeKind {
    match value {
        Constant::Unit => TreeKind::Skip,
        Constant::Boolean(b) => TreeKind::BooleanLiteral(*b),
        Constant::Byte(b) => TreeKind::ByteLiteral(*b),
        Constant::Short(s) => TreeKind::ShortLiteral(*s),
        Constant::Char(c) => TreeKind::CharLiteral(*c),
        Constant::Int(i) => TreeKind::IntLiteral(*i),
        Constant::Long(l) => TreeKind::LongLiteral(*l),
        Constant::Float(f) => TreeKind::FloatLiteral(*f),
        Constant::Double(d) => TreeKind::DoubleLiteral(*d),
        Constant::String(s) => TreeKind::StringLiteral(Utf16String::from_units(s.to_vec())),
        Constant::Null => TreeKind::Null,
    }
}
