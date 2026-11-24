// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! `try`/`catch`/`finally` (dotty's `genTry`, `genTryCatch`).

use super::encode::ir_type;
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{LocalIdent, LocalName, OriginalName, Position, Tree, TreeKind, Type, UnaryOp};
use tasty::{Erased, SymbolId};
use typer::tpd::{List, TNodeId, Tree as T};

use super::control::JAVASCRIPT_EXCEPTION;

/// The base name of the local holding a caught exception.
const EXCEPTION_LOCAL: &str = "e";
/// The classes `scala.scalajs.js.JavaScriptException` is or derives from, by full name.
const JAVASCRIPT_EXCEPTION_BASES: [&str; 10] = [
    JAVASCRIPT_EXCEPTION,
    "java.lang.RuntimeException",
    "java.lang.Exception",
    tasty::defn::THROWABLE,
    "java.io.Serializable",
    tasty::defn::PRODUCT,
    tasty::defn::EQUALS,
    tasty::defn::OBJECT,
    "scala.Matchable",
    "scala.Any",
];

/// A catch case: the type it catches, its class, the local it binds and its body.
struct Catch {
    case: TNodeId,
    tpe: Erased,
    class: Option<SymbolId>,
    bound: Option<SymbolId>,
    body: TNodeId,
}

impl Gen<'_, '_> {
    /// Generates `try` `t` (dotty's `genTry`): its block, its catches as one handler of the
    /// caught exception, and its finalizer.
    pub fn gen_try(&mut self, t: TNodeId, stat: bool) -> Result<Tree> {
        let pos = self.pos_of(t);
        let T::Try { expr, cases, finalizer } = *self.l.tpd.tree(t) else { unreachable!("a try") };
        let block = self.gen_stat_or_expr(expr, stat)?;

        let tpe = if stat { Type::Void } else { self.tree_type(t)? };
        let handled = match self.l.tpd.items(cases).is_empty() {
            true => block,
            false => self.gen_try_catch(block, cases, tpe, stat, &pos)?,
        };

        let finalizer = match finalizer {
            Some(f) => self.gen_stat(f)?,
            None => Tree::skip(pos.clone()),
        };
        Ok(match finalizer.kind {
            TreeKind::Skip => handled,
            _ => Tree::new(
                TreeKind::TryFinally { block: Box::new(handled), finalizer: Box::new(finalizer) },
                pos,
            ),
        })
    }

    /// Generates `block` with handler `cases` (dotty's `genTryCatch`): a chain of type tests of
    /// the exception, rethrown if none matches, wrapped as a `Throwable` first if a case may catch
    /// a `JavaScriptException`.
    fn gen_try_catch(
        &mut self,
        block: Tree,
        cases: List,
        tpe: Type,
        stat: bool,
        pos: &Position,
    ) -> Result<Tree> {
        let err_name = ir(LocalName::new(self.locals.fresh(Some(EXCEPTION_LOCAL))))?;
        let err_var = LocalIdent { name: err_name.clone(), pos: pos.clone() };
        let orig = Tree::new(TreeKind::VarRef { name: err_name, tpe: Type::Any }, pos.clone());
        let catches = self.l.tpd.items(cases).to_vec();
        let catches = catches.into_iter().map(|c| self.catch_case(c)).collect::<Result<Vec<_>>>()?;

        let (wrap_def, exception) = match self.might_catch_javascript_exception(&catches) {
            true => {
                let name = ir(LocalName::new(self.locals.fresh(Some(EXCEPTION_LOCAL))))?;
                let vtpe = ir_type(&throwable())?;
                let rhs = Tree::new(
                    TreeKind::UnaryOp { op: UnaryOp::WrapAsThrowable, lhs: Box::new(orig.clone()) },
                    pos.clone(),
                );
                let var = Tree::new(TreeKind::VarRef { name: name.clone(), tpe: vtpe.clone() }, pos.clone());
                let ident = LocalIdent { name, pos: pos.clone() };
                let def = TreeKind::VarDef {
                    name: ident,
                    original_name: None,
                    vtpe,
                    mutable: false,
                    rhs: Box::new(rhs),
                };
                (Tree::new(def, pos.clone()), var)
            }
            false => (Tree::skip(pos.clone()), orig.clone()),
        };

        let mut handler =
            Tree::new(TreeKind::UnaryOp { op: UnaryOp::Throw, lhs: Box::new(orig) }, pos.clone());
        for c in catches.into_iter().rev() {
            handler = self.catch_handler(c, &exception, handler, &tpe, stat)?;
        }

        let handler = Box::new(Tree::block(vec![wrap_def, handler], pos.clone()));
        let kind =
            TreeKind::TryCatch { block: Box::new(block), err_var, err_var_original_name: None, handler, tpe };
        Ok(Tree::new(kind, pos.clone()))
    }

    /// Generates catch case `c` of `exception`, `elsep` if it does not match.
    fn catch_handler(
        &mut self,
        c: Catch,
        exception: &Tree,
        elsep: Tree,
        tpe: &Type,
        stat: bool,
    ) -> Result<Tree> {
        let pos = self.pos_of(c.case);
        let body = match c.bound {
            None => self.gen_stat_or_expr(c.body, stat)?,
            Some(s) => {
                let vtpe = self.ir_type(&c.tpe)?;
                let cast = self.as_instance_of(exception.clone(), &vtpe, pos.clone())?;
                let name = self.local_ident(s, &pos)?;
                let original_name: OriginalName = self.original_local_name(s);
                let def = TreeKind::VarDef { name, original_name, vtpe, mutable: false, rhs: Box::new(cast) };
                let body = self.gen_stat_or_expr(c.body, stat)?;
                Tree::block(vec![Tree::new(def, pos.clone()), body], pos.clone())
            }
        };

        if c.tpe == throwable() {
            return Ok(body);
        }
        let cond = self.is_instance_of(exception.clone(), &c.tpe, (self.l.tpd.span(c.case), pos.clone()))?;
        let kind = TreeKind::If {
            cond: Box::new(cond),
            thenp: Box::new(body),
            elsep: Box::new(elsep),
            tpe: tpe.clone(),
        };
        Ok(Tree::new(kind, pos))
    }

    /// Reads catch case `c`: `case _: E`, `case _` or `case e: E`.
    fn catch_case(&mut self, c: TNodeId) -> Result<Catch> {
        let span = self.l.tpd.span(c);
        let T::CaseDef { pat, guard: None, body } = *self.l.tpd.tree(c) else {
            return unsupported(span, "a catch case with a guard on Scala.js");
        };
        let (tpe, class, bound) = match *self.l.tpd.tree(pat) {
            T::Typed { expr, tpt } if self.is_wildcard(expr) => {
                let tpe = self.l.tpd.tpe(tpt);
                (self.l.u.erase_boxed(tpe), self.l.u.class_symbol(tpe), None)
            }
            _ if self.is_wildcard(pat) => (throwable(), None, None),
            T::Bind { .. } => {
                let s = self.l.tpd.sym(pat).expect("a bound symbol");
                let info = self.l.u.info(s);
                (self.symbol_erasure(s), self.l.u.class_symbol(info), Some(s))
            }
            _ => return unsupported(span, "a catch pattern other than a type test on Scala.js"),
        };
        Ok(Catch { case: c, tpe, class, bound, body })
    }

    /// Whether a case of `catches` may catch a `JavaScriptException`: one catching `_` or a base
    /// class of it (dotty's `isMaybeJavaScriptException`).
    fn might_catch_javascript_exception(&self, catches: &[Catch]) -> bool {
        catches.iter().any(|c| match (c.class, c.tpe == throwable()) {
            (_, true) => true,
            (Some(class), false) => JAVASCRIPT_EXCEPTION_BASES.contains(&self.l.u.full_name(class).as_str()),
            (None, false) => false,
        })
    }

    /// Whether `t` is `_`.
    pub fn is_wildcard(&self, t: TNodeId) -> bool {
        matches!(*self.l.tpd.tree(t), T::Ident { name } if self.l.names.text(name.name) == names::nme::WILDCARD)
    }
}

/// The erasure of `Throwable`.
fn throwable() -> Erased {
    Erased::Class(tasty::defn::THROWABLE.to_owned())
}
