// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The arguments of calls (dotty's `genActualArgs`): an array literal wrapped for a repeated
//! parameter becomes Scala.js's own varargs (`WrapArray`).

use super::encode::BOXED_UNIT_CLASS;
use super::{Gen, ir};
use lower::{Known, Result};
use names::{name_kinds, nme};
use sjsir::{
    ApplyFlags, ArrayTypeRef, BaseTypeRef, ClassName, MethodIdent, MethodName, PrimRef, SimpleMethodName,
    Tree, TreeKind, Type, TypeRef,
};
use tasty::{SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree as T};

/// The object of Scala.js's varargs methods.
pub const RUNTIME_PACKAGE: &str = "scala.scalajs.runtime.package$";
/// The class of the sequences varargs methods make.
pub const SEQ: &str = "scala.collection.immutable.Seq";

/// The element type of an array a `ScalaRunTime` wrapping method takes.
#[derive(Clone, Copy)]
enum Elements {
    /// `Object` itself, not an array of it: `genericWrapArray`'s.
    Generic,
    Objects,
    BoxedUnits,
    Prim(PrimRef),
}

/// The array wrapping methods of `ScalaRunTime` and the Scala.js varargs methods replacing them,
/// with the elements of their arrays (dotty's `wrapArraySymToToVarArgsName`).
const WRAPPERS: [(&str, &str, Elements); 11] = [
    (nme::GENERIC_WRAP_ARRAY, "toGenericVarArgs", Elements::Generic),
    (nme::WRAP_REF_ARRAY, "toRefVarArgs", Elements::Objects),
    ("wrapUnitArray", "toUnitVarArgs", Elements::BoxedUnits),
    ("wrapBooleanArray", "toBooleanVarArgs", Elements::Prim(PrimRef::Boolean)),
    ("wrapCharArray", "toCharVarArgs", Elements::Prim(PrimRef::Char)),
    ("wrapByteArray", "toByteVarArgs", Elements::Prim(PrimRef::Byte)),
    ("wrapShortArray", "toShortVarArgs", Elements::Prim(PrimRef::Short)),
    ("wrapIntArray", "toIntVarArgs", Elements::Prim(PrimRef::Int)),
    ("wrapLongArray", "toLongVarArgs", Elements::Prim(PrimRef::Long)),
    ("wrapFloatArray", "toFloatVarArgs", Elements::Prim(PrimRef::Float)),
    ("wrapDoubleArray", "toDoubleVarArgs", Elements::Prim(PrimRef::Double)),
];

impl Gen<'_, '_> {
    /// Generates the arguments `args` of a call of method `m` (dotty's `genActualArgs`): for a
    /// repeated parameter, an array literal `ScalaRunTime` wraps, possibly cast, becomes the
    /// varargs of Scala.js's runtime.
    pub fn gen_args(&mut self, m: SymbolId, args: &[TNodeId]) -> Result<Vec<Tree>> {
        let repeated = self.repeated_params(m);
        let mut out = Vec::new();
        for (i, &a) in args.iter().enumerate() {
            let wrapped =
                repeated.get(i).copied().unwrap_or(false).then(|| self.wrapped_literal(a)).flatten();
            out.push(match wrapped {
                Some((wrap, literal, to)) => self.gen_var_args(wrap, literal, to)?,
                None => self.gen_expr(a)?,
            });
        }
        Ok(out)
    }

    /// Tells, of each parameter of method `m` in all its clauses, whether it is repeated; none of
    /// a value class's extension method is, made after `ElimRepeated`, but those of a Scala 2
    /// pickle.
    pub fn repeated_params(&mut self, m: SymbolId) -> Vec<bool> {
        self.repeated_elems(m).into_iter().map(|e| e.is_some()).collect()
    }

    /// Determines, of each parameter of method `m` in all its clauses, its element type if it is
    /// repeated, as `repeated_params` tells.
    pub fn repeated_elems(&mut self, m: SymbolId) -> Vec<Option<TypeId>> {
        let mut info = self.l.u.info(m);
        let mut out = Vec::new();
        let pickled = self.l.u.symbol(m).owner.is_some_and(|o| self.l.u.is_pickled(o));
        if self.l.u.symbol(m).name.ends_with(name_kinds::EXT_METH)
            && self.l.is_extension_method(m)
            && !pickled
        {
            return out;
        }
        loop {
            if let Some(p) = self.l.u.poly(info) {
                info = p.result;
            }
            let Some(method) = self.l.u.method(info) else { return out };
            let (params, result) = (method.param_types(), method.result);
            out.extend(params.into_iter().map(|p| self.l.u.repeated_elem(p)));
            info = result;
        }
    }

    /// Finds in `t` an array literal a `ScalaRunTime` method wraps, each possibly cast: the
    /// wrapping call, the literal and the index of the method in `WRAPPERS`.
    pub fn wrapped_literal(&self, t: TNodeId) -> Option<(TNodeId, TNodeId, usize)> {
        let wrap = self.uncast(t);
        let T::Apply { fun, args } = *self.l.tpd.tree(wrap) else { return None };
        let m = self.l.tpd.sym(fun)?;
        let owner = self.l.u.symbol(m).owner?;
        if !self.l.is_known(owner, Known::ScalaRunTimeClass) {
            return None;
        }
        let i = WRAPPERS.iter().position(|w| w.0 == self.l.u.symbol(m).name)?;
        let &[array] = self.l.tpd.items(args) else { return None };
        let literal = self.uncast(array);
        matches!(self.l.tpd.tree(literal), T::SeqLiteral { .. }).then_some((wrap, literal, i))
    }

    /// Strips a cast from `t` (dotty's `MaybeAsInstanceOf`).
    fn uncast(&self, t: TNodeId) -> TNodeId {
        let T::TypeApply { fun, .. } = *self.l.tpd.tree(t) else { return t };
        let T::Select { qualifier, .. } = *self.l.tpd.tree(fun) else { return t };
        let cast = self.l.tpd.sym(fun).is_some_and(|m| self.l.u.symbol(m).name == nme::AS_INSTANCE_OF);
        if cast { qualifier } else { t }
    }

    /// Calls the Scala.js varargs method `WRAPPERS[to]` with array literal `literal`, at the
    /// position of wrapping call `wrap`.
    fn gen_var_args(&mut self, wrap: TNodeId, literal: TNodeId, to: usize) -> Result<Tree> {
        let pos = self.pos_of(wrap);
        let (_, simple, elements) = WRAPPERS[to];
        let object = || ir(ClassName::new(sjsir::OBJECT_CLASS));
        let array = |base| TypeRef::Array(ArrayTypeRef { base, dimensions: 1 });
        let param = match elements {
            Elements::Generic => TypeRef::Class(object()?),
            Elements::Objects => array(BaseTypeRef::Class(object()?)),
            Elements::BoxedUnits => array(BaseTypeRef::Class(ir(ClassName::new(BOXED_UNIT_CLASS))?)),
            Elements::Prim(p) => array(BaseTypeRef::Prim(p)),
        };
        let seq = ir(ClassName::new(SEQ))?;
        let name = ir(MethodName::new(
            ir(SimpleMethodName::new(simple))?,
            vec![param],
            TypeRef::Class(seq.clone()),
        ))?;
        let receiver =
            Box::new(Tree::new(TreeKind::LoadModule(ir(ClassName::new(RUNTIME_PACKAGE))?), pos.clone()));
        let method = MethodIdent { name, pos: pos.clone() };
        let args = vec![self.gen_expr(literal)?];
        let tpe = Type::Class { name: seq, nullable: true, exact: false };
        Ok(Tree::new(TreeKind::Apply { flags: ApplyFlags::default(), receiver, method, args, tpe }, pos))
    }
}
