// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Universal equality of references (dotty's `genUniversalEqualityOp`, `genEqEqPrimitive`).

use super::encode::{ir_type, type_ref};
use super::{Gen, ir};
use lower::Result;
use names::nme;
use sjsir::{
    ApplyFlags, BinaryOp, ClassName, LocalIdent, LocalName, MethodIdent, MethodName, Position,
    SimpleMethodName, Tree, TreeKind, Type, UnaryOp,
};
use tasty::tags::FINAL;
use tasty::{Erased, SymbolId};
use typer::tpd::TNodeId;

/// The class of the static equality methods of boxed values.
const BOXES_RUN_TIME: &str = "scala.runtime.BoxesRunTime";
/// The boxed classes whose `equals` differ from `==` for `NaN` and `-0.0`.
const BOXED_FLOATS: [&str; 2] = ["java.lang.Float", "java.lang.Double"];
/// The class of `Number`, the parameter type of the `equalsNum…` methods.
const NUMBER: &str = "java.lang.Number";

/// The `BoxesRunTime` method comparing two values, by the classes they may be.
enum Comparator {
    NumNum,
    NumChar,
    NumObject,
    Objects,
}

impl Gen<'_, '_> {
    /// Generates `lhs == rhs`, `!(lhs == rhs)` if `negated`, of references `left` and `right`
    /// (dotty's `InterceptedMethods` for `!=`, then `genUniversalEqualityOp`): a reference
    /// comparison with a literal `null`, else `==`.
    pub fn gen_universal_equality(
        &mut self,
        (left, right): (TNodeId, TNodeId),
        (lhs, rhs): (Tree, Tree),
        negated: bool,
        pos: Position,
    ) -> Result<Tree> {
        let body = match matches!(lhs.kind, TreeKind::Null) || matches!(rhs.kind, TreeKind::Null) {
            true => {
                let (lhs, rhs) = (Box::new(lhs), Box::new(rhs));
                Tree::new(TreeKind::BinaryOp { op: BinaryOp::RefEq, lhs, rhs }, pos.clone())
            }
            false => self.gen_eq_eq(left, right, lhs, rhs, &pos)?,
        };
        Ok(match negated {
            true => Tree::new(TreeKind::UnaryOp { op: UnaryOp::BooleanNot, lhs: Box::new(body) }, pos),
            false => body,
        })
    }

    /// Generates `lhs == rhs` (dotty's `genEqEqPrimitive`): through `BoxesRunTime` if both may be
    /// boxed values, as `eq` of strings, else `equals` after a null test.
    fn gen_eq_eq(
        &mut self,
        left: TNodeId,
        right: TNodeId,
        lhs: Tree,
        rhs: Tree,
        pos: &Position,
    ) -> Result<Tree> {
        let eq = self.l.equality()?;
        let (lc, rc) = (self.erased_class(left), self.erased_class(right));
        if self.must_use_any_comparator(left, right, lc, rc) {
            let derives =
                |g: &mut Self, c: Option<SymbolId>, base| c.is_some_and(|c| g.l.u.derives_from(c, base));
            let comparator = match derives(self, lc, eq.number) {
                false => Comparator::Objects,
                true if derives(self, rc, eq.number) => Comparator::NumNum,
                true if derives(self, rc, eq.character) => Comparator::NumChar,
                true => Comparator::NumObject,
            };
            return boxes_run_time_equals(comparator, lhs, rhs, pos);
        }
        if lc.is_some_and(|c| c == self.l.u.defn().string) {
            return Ok(Tree::new(
                TreeKind::BinaryOp { op: BinaryOp::RefEq, lhs: Box::new(lhs), rhs: Box::new(rhs) },
                pos.clone(),
            ));
        }

        let (ltemp, lref) = self.temp(lhs, pos)?;
        let (rtemp, rref) = self.temp(rhs, pos)?;
        let null = || Box::new(Tree::new(TreeKind::Null, pos.clone()));
        let ref_eq = |v: &Tree| {
            Tree::new(
                TreeKind::BinaryOp { op: BinaryOp::RefEq, lhs: Box::new(v.clone()), rhs: null() },
                pos.clone(),
            )
        };
        let equals = self.apply_method(lref.clone(), eq.any_equals, vec![rref.clone()], pos)?;
        let test = TreeKind::If {
            cond: Box::new(ref_eq(&lref)),
            thenp: Box::new(ref_eq(&rref)),
            elsep: Box::new(equals),
            tpe: Type::Boolean,
        };
        Ok(Tree::block(vec![ltemp, rtemp, Tree::new(test, pos.clone())], pos.clone()))
    }

    /// Defines a fresh local of `value`, and returns the definition and a reference to it.
    fn temp(&mut self, value: Tree, pos: &Position) -> Result<(Tree, Tree)> {
        let name = ir(LocalName::new(self.locals.fresh(None)))?;
        let vtpe = value.tpe();
        let var = Tree::new(TreeKind::VarRef { name: name.clone(), tpe: vtpe.clone() }, pos.clone());
        let name = LocalIdent { name, pos: pos.clone() };
        let def = TreeKind::VarDef { name, original_name: None, vtpe, mutable: false, rhs: Box::new(value) };
        Ok((Tree::new(def, pos.clone()), var))
    }

    /// Whether either side is of a JS type or may be a boxed number, character or boolean at run
    /// time, unless both are of the same final class other than `Float` and `Double`.
    fn must_use_any_comparator(
        &mut self,
        left: TNodeId,
        right: TNodeId,
        lc: Option<SymbolId>,
        rc: Option<SymbolId>,
    ) -> bool {
        let js = [lc, rc].into_iter().flatten().any(|c| self.is_js_type(c));
        if js || !(self.is_maybe_boxed(lc) && self.is_maybe_boxed(rc)) {
            return js;
        }
        let same_type = self.singleton(left) == self.singleton(right) && lc == rc;
        let final_class = |g: &Self, c: Option<SymbolId>| c.is_some_and(|c| g.l.u.symbol(c).flags.has(FINAL));
        let same_finals = same_type && final_class(self, lc) && final_class(self, rc);
        !same_finals || lc.is_some_and(|c| BOXED_FLOATS.contains(&self.l.u.binary_name(c).as_str()))
    }

    /// Whether class `c` is `Object`, `Serializable` or `Comparable`, or a subclass of `Number`,
    /// `Character` or `Boolean` (dotty's `isMaybeBoxed`).
    fn is_maybe_boxed(&mut self, c: Option<SymbolId>) -> bool {
        let (Ok(eq), Some(c)) = (self.l.equality(), c) else { return false };
        let bases = [eq.number, eq.character, eq.boolean];
        c == self.l.u.defn().object
            || [eq.serializable, eq.comparable].contains(&c)
            || bases.into_iter().any(|base| self.l.u.derives_from(c, base))
    }

    /// Determines the class `t` erases to.
    fn erased_class(&mut self, t: TNodeId) -> Option<SymbolId> {
        let Erased::Class(name) = lower::erased_type(self.l, t) else { return None };
        if let Some(c) = self.l.u.class_of_binary_name(&name) {
            return Some(c);
        }
        let tpe = self.l.u.class_ref(&name);
        self.l.u.class_symbol(tpe)
    }

    /// Determines `t`'s singleton type if it refers to `this`, a local value, an object or a field.
    fn singleton(&mut self, t: TNodeId) -> Option<tasty::TypeId> {
        let tpe = self.l.tpd.tpe(t);
        let singleton = match *self.l.u.ty(tpe) {
            tasty::Type::This(_) => true,
            tasty::Type::Sym(_, s) if !self.l.u.is_type_symbol(s) => {
                let in_class = self.l.u.symbol(s).owner.is_some_and(|o| self.l.u.is_class(o));
                !in_class || self.l.u.symbol(s).kind == tasty::Kind::Val || self.l.u.is_module(s)
            }
            _ => false,
        };
        singleton.then_some(tpe)
    }
}

/// Calls the `BoxesRunTime` method of `comparator` on `lhs` and `rhs`.
fn boxes_run_time_equals(comparator: Comparator, lhs: Tree, rhs: Tree, pos: &Position) -> Result<Tree> {
    let class = |name: &str| Erased::Class(name.to_owned());
    let (name, params) = match comparator {
        Comparator::NumNum => ("equalsNumNum", [NUMBER, NUMBER]),
        Comparator::NumChar => ("equalsNumChar", [NUMBER, "java.lang.Character"]),
        Comparator::NumObject => ("equalsNumObject", [NUMBER, tasty::defn::OBJECT]),
        Comparator::Objects => (nme::EQUALS, [tasty::defn::OBJECT, tasty::defn::OBJECT]),
    };
    let params = params.map(class);
    let method = StaticMethod { class: BOXES_RUN_TIME, name, params: &params, result: &Erased::Prim('z') };
    method.apply(vec![lhs, rhs], pos)
}

/// A static method of a runtime class, by its erased signature.
pub struct StaticMethod<'s> {
    pub class: &'s str,
    pub name: &'s str,
    pub params: &'s [Erased],
    pub result: &'s Erased,
}

impl StaticMethod<'_> {
    /// Calls the method with `args` (dotty's `genApplyStatic`).
    pub fn apply(&self, args: Vec<Tree>, pos: &Position) -> Result<Tree> {
        let params = self.params.iter().map(type_ref).collect::<Result<Vec<_>>>()?;
        let simple = ir(SimpleMethodName::new(self.name))?;
        let method = ir(MethodName::new(simple, params, type_ref(self.result)?))?;
        let method = MethodIdent { name: method, pos: pos.clone() };
        let class_name = ir(ClassName::new(self.class))?;
        let tpe = ir_type(self.result)?;
        let kind = TreeKind::ApplyStatic { flags: ApplyFlags::default(), class_name, method, args, tpe };
        Ok(Tree::new(kind, pos.clone()))
    }
}
