// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//! Terms (dotty's `readTree`): the tags of the subset read, each typed as `TypeAssigner` types
//! it; the others refused.

use super::{Refusal, Unpickler};
use crate::tpd::{Build, TNodeId, Tree as T};
use syntax::ast::Span;
use syntax::ast::constant::Constant;
use tasty::NodeId;
use tasty::tags::*;

impl Unpickler<'_> {
    /// The term at `id`.
    pub fn term(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let k = self.kids(id);
        let t = match self.tag(id) {
            SHAREDterm => {
                let addr = self.ast().node(id).a as u32;
                let target = self.ast().at(addr).ok_or("a dangling shared tree read from TASTy")?;
                self.term(target)?
            }
            IDENT => self.ident(id)?,
            SELECT => self.select(id)?,
            SELECTin => self.select_in(id)?,
            QUALTHIS => self.qual_this(id)?,
            NAMEDARG => {
                let (name, arg) = (self.tname(id, false), self.term(k[0])?);
                let tpe = self.tpd.get(arg).tpe;
                self.bare(T::NamedArg { name, arg }, tpe, None)
            }
            APPLY => {
                let fun = self.term(k[0])?;
                let nested = self.nested_splice_type(fun)?.filter(|_| k.len() == 2);
                let step = if nested.is_some() { -1 } else { 0 };
                self.level += step;
                let args = k[1..].iter().map(|&a| self.term(a)).collect::<Result<Vec<_>, _>>();
                self.level -= step;
                let args = args?;
                if args.is_empty() && self.is_parameterless_call(fun) {
                    return Ok(self.positioned(id, fun));
                }
                match (nested, &args[..]) {
                    (Some(tpt), &[content]) => self.nested_splice(tpt, content)?,
                    _ => {
                        let args = self.java_annotation_args(fun, args);
                        let tpe = self.apply_type(fun, &args)?;
                        let args = self.tpd.list(&args);
                        self.bare(T::Apply { fun, args }, Some(tpe), None)
                    }
                }
            }
            TYPEAPPLY => {
                let fun = self.term(k[0])?;
                let args = k[1..].iter().map(|&a| self.tpt(a)).collect::<Result<Vec<_>, _>>()?;
                let tpe = self.type_apply_type(fun, &args)?;
                let args = self.tpd.list(&args);
                self.bare(T::TypeApply { fun, args }, Some(tpe), None)
            }
            TYPED => {
                let (expr, tpt) = (self.term(k[0])?, self.tpt(k[1])?);
                let tpe = self.tpd.tpe(tpt);
                self.bare(T::Typed { expr, tpt }, Some(tpe), None)
            }
            ASSIGN => {
                let (lhs, rhs) = (self.term(k[0])?, self.term(k[1])?);
                let unit = self.class_type(crate::defn::UNIT)?;
                self.bare(T::Assign { lhs, rhs }, Some(unit), None)
            }
            WHILE => {
                let (cond, body) = (self.term(k[0])?, self.term(k[1])?);
                let unit = self.class_type(crate::defn::UNIT)?;
                self.bare(T::WhileDo { cond, body }, Some(unit), None)
            }
            IF => {
                let (inline, k) = (k.len() == 4, &k[k.len() - 3..]);
                let (cond, thenp, elsep) = (self.term(k[0])?, self.term(k[1])?, self.term(k[2])?);
                let tpe = self.u.lub(self.tpd.tpe(thenp), self.tpd.tpe(elsep));
                self.bare(T::If { cond, thenp, elsep, inline }, Some(tpe), None)
            }
            BLOCK => self.block(id)?,
            LAMBDA => self.closure(id)?,
            INLINED => self.inlined(id)?,
            NEW => {
                let tpt = self.tpt(k[0])?;
                let tpe = self.tpd.tpe(tpt);
                self.bare(T::New { tpt }, Some(tpe), None)
            }
            MATCH => self.match_(id)?,
            TRY => self.try_(id)?,
            THROW => self.throw(id)?,
            BIND => self.bind(id)?,
            ALTERNATIVE => self.alternative(id)?,
            UNAPPLY => self.unapply(id)?,
            RETURN => self.return_(id)?,
            REPEATED => {
                let elemtpt = self.tpt(k[0])?;
                let elems = k[1..].iter().map(|&e| self.term(e)).collect::<Result<Vec<_>, _>>()?;
                let seq = self.class_symbol(crate::defn::IMMUTABLE_SEQ)?;
                let elem = self.tpd.tpe(elemtpt);
                let tpe = crate::defn::applied(self.u, seq, vec![elem]);
                let elems = self.tpd.list(&elems);
                self.bare(T::SeqLiteral { elems, elemtpt }, Some(tpe), None)
            }
            SUPER => self.super_(id)?,
            SELECTouter => return Err("outer selection read from TASTy"),
            SPLICE if self.reads_staged() => self.splice(id)?,
            QUOTE if self.reads_staged() => self.quote(id)?,
            HOLE if self.holes.is_some() => self.hole(id)?,
            QUOTEPATTERN if self.reads_quotes() => self.quote_pattern(id)?,
            SPLICEPATTERN if self.reads_quotes() => self.splice_pattern(id)?,
            QUOTE | SPLICE | HOLE | QUOTEPATTERN | SPLICEPATTERN => return Err("quote read from TASTy"),
            APPLYsigpoly => return Err("signature polymorphic call read from TASTy"),
            _ => self.path(id)?,
        };
        self.check_type(t)?;
        Ok(self.positioned(id, t))
    }

    /// `return expr` at `id` from the method whose definition it refers to, `()` for no `expr`.
    fn return_(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        const UNKNOWN: Refusal = "return from an unknown method read from TASTy";
        let def = self.ast().at(self.ast().node(id).a as u32).ok_or(UNKNOWN)?;
        let method = self.u.defined_at(self.file, def).ok_or(UNKNOWN)?;
        let unit = self.class_symbol(crate::defn::UNIT)?;

        let expr = match self.kids(id).first() {
            Some(&e) => self.term(e)?,
            None => Build::new(self.tpd, self.u, self.names, unit).literal(Constant::Unit, Span::NONE),
        };
        Ok(Build::new(self.tpd, self.u, self.names, unit).return_(expr, method, Span::NONE))
    }
}
