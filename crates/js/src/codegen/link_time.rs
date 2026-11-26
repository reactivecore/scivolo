// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! `LinkingInfo.linkTimeIf` and its conditions (dotty's `genJSPrimitive` for `LINKTIME_IF`,
//! `genLinkTimeExpr`).

use super::Gen;
use lower::Result;
use names::nme;
use sjsir::{BinaryOp, Position, Tree, TreeKind, Type, UnaryOp, Utf16String};
use syntax::ast::constant::Constant;
use tasty::TypeId;
use typer::tpd::{TNodeId, Tree as T};

/// The full name of `LinkingInfo.linkTimeIf`.
const LINK_TIME_IF: &str = "scala.scalajs.LinkingInfo$.linkTimeIf";
/// The annotation naming the link-time property a method reads.
const LINK_TIME_PROPERTY: &str = "scala.scalajs.annotation.linkTimeProperty";
/// dotty's error on a condition of `linkTimeIf` the linker cannot evaluate.
const INVALID_CONDITION: &str = "Illegal expression in the condition of a linkTimeIf. \
    Valid expressions are: boolean and int primitives; \
    references to link-time properties; \
    primitive operations on booleans; \
    and comparisons on ints.";

impl Gen<'_, '_> {
    /// Generates `linkTimeIf(cond)(thenp)(elsep)` of type tree `t`, a statement if `stat`: an IR
    /// link-time `if` the linker decides by `cond`.
    pub fn gen_link_time_if(&mut self, t: TNodeId, args: &[TNodeId], stat: bool) -> Result<Tree> {
        let pos = self.pos_of(t);
        let cond = Box::new(self.gen_link_time_expr(args[0])?);
        let thenp = Box::new(self.gen_expr(args[1])?);
        let elsep = Box::new(self.gen_expr(args[2])?);
        let tpe = if stat { Type::Void } else { self.tree_type(t)? };
        Ok(Tree::new(TreeKind::LinkTimeIf { cond, thenp, elsep, tpe }, pos))
    }

    /// Retypes `value`, generated of `t`, to `to` for a cast to `target` (dotty's `genTypeApply`
    /// of `linkTimeIf(cond)(thenp)(elsep).asInstanceOf[T]`) if `t` is a call of `linkTimeIf`
    /// whose branches conform to `target`, which makes the cast redundant; tells whether it did.
    pub fn retype_link_time_if(
        &mut self,
        t: TNodeId,
        (value, target): (&mut Tree, TypeId),
        to: &Type,
    ) -> bool {
        let TreeKind::LinkTimeIf { tpe, .. } = &mut value.kind else { return false };
        if !self.is_link_time_if_of(t, target) {
            return false;
        }
        *tpe = to.clone();
        true
    }

    /// Tells whether `t` is a call `linkTimeIf(cond)(thenp)(elsep)` whose branches conform to
    /// `to`.
    fn is_link_time_if_of(&mut self, t: TNodeId, to: TypeId) -> bool {
        let T::Apply { fun, args } = *self.l.tpd.tree(t) else { return false };
        let fun = self.called_fun(fun);
        let Some(m) = self.l.tpd.sym(fun) else { return false };
        let &[_, thenp, elsep] = self.l.tpd.items(args) else { return false };
        let (thenp, elsep) = (self.l.tpd.tpe(thenp), self.l.tpd.tpe(elsep));
        self.l.u.full_name(m) == LINK_TIME_IF
            && self.l.u.is_subtype(thenp, to)
            && self.l.u.is_subtype(elsep, to)
    }

    /// Generates condition `t` of a `linkTimeIf`: a boolean or int literal, a read of a
    /// link-time property, or a primitive operation on booleans or comparison of ints of such
    /// conditions; another expression is dotty's error.
    fn gen_link_time_expr(&mut self, t: TNodeId) -> Result<Tree> {
        let pos = self.pos_of(t);
        let invalid = |g: &mut Self| {
            g.l.report_error(g.l.tpd.span(t), INVALID_CONDITION);
            Ok(Tree::new(TreeKind::BooleanLiteral(false), pos.clone()))
        };
        let (fun, args) = match *self.l.tpd.tree(t) {
            T::Literal { value: Constant::Boolean(b) } => {
                return Ok(Tree::new(TreeKind::BooleanLiteral(b), pos));
            }
            T::Literal { value: Constant::Int(i) } => return Ok(Tree::new(TreeKind::IntLiteral(i), pos)),
            T::Apply { fun, args } => (self.called_fun(fun), self.l.tpd.items(args).to_vec()),
            T::Select { .. } => (t, Vec::new()),
            _ => return invalid(self),
        };
        let Some(m) = self.l.tpd.sym(fun) else { return invalid(self) };
        if let Some(name) = self.l.u.annotation_literal(m, LINK_TIME_PROPERTY) {
            let tpe = self.tree_type(t)?;
            return Ok(Tree::new(
                TreeKind::LinkTimeProperty { name: Utf16String::from(name.as_str()), tpe },
                pos,
            ));
        }
        let T::Select { qualifier, .. } = *self.l.tpd.tree(fun) else { return invalid(self) };
        let name = self.l.u.symbol(m).name.clone();
        let Some(op) = self.link_time_op(qualifier, &name, args.len())? else { return invalid(self) };
        let lhs = self.gen_link_time_expr(qualifier)?;
        let rhs = match args.first() {
            Some(&a) => Some(self.gen_link_time_expr(a)?),
            None => None,
        };
        Ok(op.tree(lhs, rhs, &pos))
    }

    /// Determines the operation `name` of `args` arguments on receiver `qualifier` is in a
    /// link-time condition, if it is one of a `Boolean` or `Int` primitive.
    fn link_time_op(&mut self, qualifier: TNodeId, name: &str, args: usize) -> Result<Option<LinkTimeOp>> {
        let boolean = |op| Some(LinkTimeOp::Binary(op));
        Ok(match (self.tree_type(qualifier)?, name, args) {
            (Type::Boolean, nme::UNARY_NOT, 0) => Some(LinkTimeOp::Not),
            (Type::Boolean, nme::EQ, 1) => boolean(BinaryOp::BooleanEq),
            (Type::Boolean, nme::NE | nme::XOR, 1) => boolean(BinaryOp::BooleanNe),
            (Type::Boolean, nme::OR, 1) => boolean(BinaryOp::BooleanOr),
            (Type::Boolean, nme::AND, 1) => boolean(BinaryOp::BooleanAnd),
            (Type::Boolean, nme::ZOR, 1) => Some(LinkTimeOp::Or),
            (Type::Boolean, nme::ZAND, 1) => Some(LinkTimeOp::And),
            (Type::Int, nme::EQ, 1) => boolean(BinaryOp::IntEq),
            (Type::Int, nme::NE, 1) => boolean(BinaryOp::IntNe),
            (Type::Int, nme::LT, 1) => boolean(BinaryOp::IntLt),
            (Type::Int, nme::LE, 1) => boolean(BinaryOp::IntLe),
            (Type::Int, nme::GT, 1) => boolean(BinaryOp::IntGt),
            (Type::Int, nme::GE, 1) => boolean(BinaryOp::IntGe),
            _ => None,
        })
    }
}

/// An operation in a link-time condition.
enum LinkTimeOp {
    Not,
    Binary(BinaryOp),
    /// `||`, a link-time `if` of its left side.
    Or,
    /// `&&`, a link-time `if` of its left side.
    And,
}

impl LinkTimeOp {
    /// Applies the operation to `lhs` and `rhs`, which a binary operation has.
    fn tree(self, lhs: Tree, rhs: Option<Tree>, pos: &Position) -> Tree {
        let node = |kind| Box::new(Tree::new(kind, pos.clone()));
        let (lhs, rhs) = (Box::new(lhs), rhs.map(Box::new));
        let kind = match (self, rhs) {
            (LinkTimeOp::Not, _) => TreeKind::UnaryOp { op: UnaryOp::BooleanNot, lhs },
            (LinkTimeOp::Binary(op), Some(rhs)) => TreeKind::BinaryOp { op, lhs, rhs },
            (LinkTimeOp::Or, Some(rhs)) => {
                let thenp = node(TreeKind::BooleanLiteral(true));
                TreeKind::LinkTimeIf { cond: lhs, thenp, elsep: rhs, tpe: Type::Boolean }
            }
            (LinkTimeOp::And, Some(rhs)) => {
                let elsep = node(TreeKind::BooleanLiteral(false));
                TreeKind::LinkTimeIf { cond: lhs, thenp: rhs, elsep, tpe: Type::Boolean }
            }
            (_, None) => unreachable!("a binary operation's right side"),
        };
        Tree::new(kind, pos.clone())
    }
}
