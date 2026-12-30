// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeBodyBuilder.scala
//! Arrays and casts (dotty's `genArrayOp`, `genArrayValue`, `genTypeApply`).

use super::body::Body;
use super::descriptors::{NOTHING, NULL, class_internal, descriptor};
use super::{Gen, unsupported};
use classfile::{ARRAYLENGTH, DUP, Kind};
use lower::Result;
use names::nme;
use syntax::ast::Span;
use typer::tpd::{List, TNodeId, Tree};

/// The binary name of `scala.runtime.Arrays`'s module class.
const ARRAYS: &str = "scala.runtime.Arrays$";

impl Gen<'_, '_> {
    /// Call `t` of `fun` with `args` if it is `new Array[T](n)` or an array's `apply`, `update` or
    /// `length`; `None` for another call.
    pub fn array_op(&mut self, b: &mut Body, t: TNodeId, fun: TNodeId, args: List) -> Result<Option<i32>> {
        let Some(m) = self.l.tpd.sym(fun) else { return Ok(None) };
        let owner = self.l.u.symbol(m).owner.map(|o| self.l.u.binary_name(o));
        let Tree::Select { qualifier, .. } = *self.l.tpd.tree(fun) else { return Ok(None) };
        if owner.as_deref() == Some(ARRAYS) && self.l.u.symbol(m).name == nme::NEW_ARRAY {
            return self.new_array(b, args);
        }
        if owner.as_deref() != Some("scala.Array") {
            return Ok(None);
        }
        let args = self.l.tpd.items(args).to_vec();
        let name = self.l.u.symbol(m).name.clone();
        let array = match *self.l.tpd.tree(qualifier) {
            Tree::New { .. } => t,
            _ => qualifier,
        };
        let desc = self.desc_of(array);
        let Some(elem) = desc.strip_prefix('[').map(str::to_owned) else {
            return unsupported(self.l.tpd.span(t), "operations on generic arrays");
        };
        if array == t {
            return self.new_array_of_length(b, t, &args, &elem).map(Some);
        }
        self.expr(b, array)?;
        let slots = match (name.as_str(), &args[..]) {
            (nme::APPLY, &[i]) => {
                self.operand(b, i, Kind::Int)?;
                b.code.element(&elem, false);
                if elem == NULL {
                    super::callee::adapt_value(b, fun, NULL);
                }
                classfile::value_slots(&elem)
            }
            (nme::UPDATE, &[i, value]) => {
                self.operand(b, i, Kind::Int)?;
                let own = self.desc_of(value);
                let references = [&elem, &own].iter().all(|d| Kind::of(d) == Kind::Reference);
                let own = if references { own } else { elem.clone() };
                self.expr_expect(b, value, &own)?;
                b.code.element(&elem, true);
                0
            }
            (nme::LENGTH, []) => {
                b.code.insn(ARRAYLENGTH);
                1
            }
            _ => return unsupported(self.l.tpd.span(t), "array operations"),
        };
        self.line(b, t);
        Ok(Some(slots))
    }

    /// `new Array[E](length)`, tree `t` with arguments `args`, for elements of descriptor `elem`.
    fn new_array_of_length(&mut self, b: &mut Body, t: TNodeId, args: &[TNodeId], elem: &str) -> Result<i32> {
        let &[length] = args else {
            return unsupported(self.l.tpd.span(t), "arrays of several dimensions");
        };
        let uncast = b.uncast_array.take() == Some(t);
        self.operand(b, length, Kind::Int)?;
        b.code.new_array(b.pool, elem);
        if !uncast {
            b.code.checkcast(b.pool, &format!("[{elem}"));
        }
        Ok(1)
    }

    /// `scala.runtime.Arrays.newArray(classOf[E], classOf[A], Array(n, ..))` with `args` as a new
    /// array of type `A` with the lengths `n, ..` of its outer dimensions, as `Array.ofDim[E](n,
    /// ..)` makes it (dotty's `mkArrayConstructorCall`); `None` for other arguments.
    fn new_array(&mut self, b: &mut Body, args: List) -> Result<Option<i32>> {
        let &[_, class, lengths] = self.l.tpd.items(args) else { return Ok(None) };
        let (&Tree::ClassLiteral { tpe }, &Tree::SeqLiteral { elems, .. }) =
            (self.l.tpd.tree(class), self.l.tpd.tree(lengths))
        else {
            return Ok(None);
        };
        let array = descriptor(&self.l.u.erase(tpe));
        let lengths = self.l.tpd.items(elems).to_vec();
        let dims = array.bytes().take_while(|&c| c == b'[').count();
        let Some(n) = u8::try_from(lengths.len()).ok().filter(|&n| n > 0 && usize::from(n) <= dims) else {
            return Ok(None);
        };
        for length in lengths {
            self.operand(b, length, Kind::Int)?;
        }
        match n {
            1 => b.code.new_array(b.pool, &array[1..]),
            _ => b.code.multi_new_array(b.pool, &array, n),
        }
        Ok(Some(1))
    }

    /// Array literal `t` of `elems`: the array, then each element stored.
    pub fn array_literal(&mut self, b: &mut Body, t: TNodeId, elems: List) -> Result<i32> {
        let desc = self.desc_of(t);
        let Some(elem) = desc.strip_prefix('[').map(str::to_owned) else {
            return unsupported(self.l.tpd.span(t), "a sequence literal that is not an array");
        };
        let elems = self.l.tpd.items(elems).to_vec();
        let length = i32::try_from(elems.len()).unwrap_or(i32::MAX);
        b.push("L");
        b.code.int(b.pool, length);
        b.code.new_array(b.pool, &elem);
        for (i, e) in elems.into_iter().enumerate() {
            b.push("L");
            b.code.insn(DUP);
            b.push("I");
            b.code.int(b.pool, i as i32);
            self.expr_expect(b, e, &elem)?;
            b.code.element(&elem, true);
        }
        Ok(1)
    }

    /// `qualifier.isInstanceOf[T]` or `qualifier.asInstanceOf[T]` of type application `t`.
    pub fn type_test(&mut self, b: &mut Body, t: TNodeId, fun: TNodeId, targs: List) -> Result<i32> {
        let sent = b.sent_phantom.take() == Some(t);
        let span = self.l.tpd.span(t);
        let (Tree::Select { qualifier, .. }, Some(m)) = (self.l.tpd.tree(fun).clone(), self.l.tpd.sym(fun))
        else {
            return unsupported(span, "type applications without a call");
        };
        let &[targ] = self.l.tpd.items(targs) else {
            return unsupported(span, "a type test of several types");
        };
        let tested = self.l.u.erase_boxed(self.l.tpd.tpe(targ));
        let from = self.desc_of(qualifier);
        let to = descriptor(&tested);
        let reference = |d: &str| Kind::of(d) == Kind::Reference;
        use tasty::Erased::{Array, Class, Nothing, Null};
        let class_or_array = matches!(tested, Class(_) | Array(_) | Nothing | Null);
        if !reference(&to) || !class_or_array {
            return unsupported(span, "type tests and casts to primitive types");
        }
        let cast = self.l.u.symbol(m).name == nme::AS_INSTANCE_OF && matches!(tested, Array(_));
        if cast {
            b.uncast_array = Some(qualifier);
        }
        match reference(&from) {
            true if cast => _ = self.qualifier(b, qualifier)?,
            true => _ = self.expr(b, qualifier)?,
            false => self.box_value(b, qualifier)?,
        }
        b.uncast_array = None;
        let null_dropped = matches!(tested, Class(_))
            && !self.l.u.is_module_erasure(self.l.tpd.tpe(targ))
            && (lower::backend::equality::is_null(self.l, qualifier) || self.is_null_value(qualifier, span))
            && self.is_written(qualifier, span);
        let nothing_dropped = from == NOTHING && !b.code.live();
        match self.l.u.symbol(m).name.as_str() {
            nme::IS_INSTANCE_OF => b.code.instance_of(b.pool, &class_internal(&tested)),
            nme::AS_INSTANCE_OF if null_dropped || nothing_dropped => {}
            nme::AS_INSTANCE_OF => {
                b.code.checkcast(b.pool, &class_internal(&tested));
                if !sent {
                    super::callee::adapt_value(b, t, &to);
                }
            }
            _ => return unsupported(span, "type applications without a call"),
        }
        Ok(1)
    }

    /// Whether `qualifier` of a cast written at `span` is a `Null$` value: of type `Null` and no
    /// call of a method of another erased result.
    fn is_null_value(&mut self, qualifier: TNodeId, span: Span) -> bool {
        let other =
            matches!(self.call_result(qualifier), Some(tasty::Erased::Class(_) | tasty::Erased::Array(_)));
        span.start() < span.end() && self.desc_of(qualifier) == NULL && !other
    }

    /// Whether `qualifier` of a cast at `span` is cast in the source, which erasure drops the cast
    /// of where `qualifier` is of type `Null`; the casts phases add have no extent, a `null`
    /// inlined from another source has the call's.
    fn is_written(&self, qualifier: TNodeId, span: Span) -> bool {
        let at = self.l.tpd.span(qualifier);
        at.start() < at.end() && at != span || self.l.is_from_other_source(qualifier)
    }
}
