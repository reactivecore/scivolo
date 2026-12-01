// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! Type trees (dotty's `readTpt`): type identifiers, selections and applications, singleton and
//! by-name and annotated types, and types read as `TypeTree`s.

use super::{Refusal, Unpickler};
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::seen_from::normalized;
use tasty::tags::*;
use tasty::{NodeId, Type};

impl Unpickler<'_> {
    /// Reads the type tree at TASTy node `id` of a library inline body as a typed tree (dotty's
    /// `readTpt`):
    /// - type names, selections, applications, singleton, by-name, bounds, annotated types and
    ///   type lambdas keep their shape; an applied type with bound pattern variables (`List[t]`)
    ///   takes its type from the typed arguments;
    /// - refinements (`A { def f: Int }`) and match types in a whole file, and any other type,
    ///   become a plain type tree of their type.
    ///
    /// Refuses refinements and match types in an inline body, and blocks in type position.
    pub fn tpt(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let k = self.kids(id);
        let t = match self.tag(id) {
            SHAREDterm => {
                let target = self.ast().deref(id);
                self.tpt(target)?
            }
            IDENTtpt => {
                let tpe = self.ty(id);
                let sym = match self.u.type_ref(tpe) {
                    Some((p, n)) => self.u.resolve(p, n, true),
                    None => self.u.sym_of(tpe),
                };
                let name = self.tname(id, true);
                self.bare(T::Ident { name }, Some(tpe), sym)
            }
            SELECTtpt => self.select(id)?,
            SINGLETONtpt => {
                let reference = self.term(k[0])?;
                let tpe = self.tpd.get(reference).tpe;
                self.bare(T::SingletonTypeTree { reference }, tpe, None)
            }
            BYNAMEtpt => {
                let result = self.tpt(k[0])?;
                let tpe = self.tpd.tpe(result);
                let tpe = self.u.intern_type(Type::ByName(tpe));
                self.bare(T::ByNameTypeTree { result }, Some(tpe), None)
            }
            APPLIEDtpt => {
                let tpt = self.tpt(k[0])?;
                let args = k[1..].iter().map(|&a| self.tpt(a)).collect::<Result<Vec<_>, _>>()?;
                let tpe = match k[1..].iter().any(|&a| self.binds_type(a)) {
                    true => {
                        let arg_types: Vec<_> = args.iter().map(|&a| self.tpd.tpe(a)).collect();
                        self.u.intern_applied(self.tpd.tpe(tpt), &arg_types)
                    }
                    false => self.ty(id),
                };
                let tpe = normalized(self.u, tpe);
                let args = self.tpd.list(&args);
                self.bare(T::AppliedTypeTree { tpt, args }, Some(tpe), None)
            }
            EXPLICITtpt => self.tpt(k[0])?,
            BIND => self.type_bind(id)?,
            TYPEBOUNDStpt => {
                let lo = self.tpt(k[0])?;
                let hi = k.get(1).map(|&h| self.tpt(h)).transpose()?.unwrap_or(lo);
                let alias = k.get(2).map(|&a| self.tpt(a)).transpose()?;
                let tpe = self.u.intern_type(Type::Bounds(self.tpd.tpe(lo), self.tpd.tpe(hi)));
                self.bare(T::TypeBoundsTree { lo, hi, alias }, Some(tpe), None)
            }
            ANNOTATEDtpt => {
                let arg = self.tpt(k[0])?;
                let annot = self.term(k[1])?;
                let annot_tpe = self.tpd.tpe(annot);
                let tpe = self.u.intern_type(Type::Annotated(self.tpd.tpe(arg), annot_tpe));
                self.bare(T::Annotated { arg, annot }, Some(tpe), None)
            }
            LAMBDAtpt => {
                let (body, params) = k.split_last().ok_or("type lambda without a body")?;
                let syms = params.iter().map(|&p| self.define_local(p)).collect::<Result<Vec<_>, _>>()?;
                let mut tparams = Vec::new();
                for (&p, s) in params.iter().zip(syms) {
                    let (rhs, name) = (self.tpt(self.kids(p)[0])?, self.tname(p, true));
                    let t = self.bare(T::TypeDef { name, rhs }, None, Some(s));
                    tparams.push(self.positioned(p, t));
                }
                let body = self.tpt(*body)?;
                let tpe = self.ty(id);
                let tparams = self.tpd.list(&tparams);
                self.bare(T::LambdaTypeTree { tparams, body }, Some(tpe), None)
            }
            BLOCK => self.type_block(id)?,
            REFINEDtpt | MATCHtpt if self.stubs.is_some() => {
                let tpe = self.ty(id);
                self.bare(T::TypeTree { inferred: false }, Some(tpe), None)
            }
            REFINEDtpt | MATCHtpt | HOLE => {
                return Err("type tree of another kind read from TASTy");
            }
            _ => {
                let tpe = self.ty(id);
                self.bare(T::TypeTree { inferred: false }, Some(tpe), None)
            }
        };
        self.check_type(t)?;
        Ok(self.positioned(id, t))
    }

    /// `BLOCK` in type position, as TASTy before 3.5 holds the shape of a quote pattern
    /// (`'[List[t]]`): the type definitions of its type variables with their annotations, then
    /// the type tree, typed as the type tree (dotty's `readTpt`).
    /// Whether the type tree at `id` binds a type variable, also nested (`(h *: t, u)`).
    fn binds_type(&self, id: NodeId) -> bool {
        self.tag(id) == BIND || self.kids(id).into_iter().any(|k| self.binds_type(k))
    }

    fn type_block(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let k = self.kids(id);
        let mut stats = Vec::new();
        for &s in &k[1..] {
            if self.tag(s) != TYPEDEF {
                return Err("a type block of another kind read from TASTy");
            }
            let sym = self.define_local(s)?;
            for annot in self.annotations(s)? {
                if let Some(c) = self.u.class_symbol(self.tpd.tpe(annot)) {
                    self.u.annotate(sym, c);
                }
                self.tpd.annotate(sym, annot);
            }
            stats.push(self.type_def(s)?);
        }
        let tpt = self.tpt(k[0])?;
        let tpe = self.tpd.tpe(tpt);
        let stats = self.tpd.list(&stats);
        Ok(self.bare(T::Block { stats, expr: tpt }, Some(tpe), None))
    }
}
