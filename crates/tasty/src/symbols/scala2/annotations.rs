// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/unpickleScala2/Scala2Unpickler.scala
//! Annotations of a pickle (dotty's `readSymbolAnnotation`, `readAnnotation`, the `ANNOTATEDtpe`
//! case of `readType`): their classes and, of symbol annotations, a string literal or path first
//! argument.

use super::super::{SymbolId, Universe};
use super::format::{ANNOTINFO, IDENTtree, LITERALstring, LITERALtree, SELECTtree, SYMANNOT, TREE};
use super::{Sym, Unpickler};
use crate::types::{Type, TypeId};

impl Unpickler {
    /// Annotates the symbols this pickle entered with the classes of their `SYMANNOT` entries and
    /// records the string literal of a first argument, `None` for another one; an annotation
    /// whose class is not read is left out, as dotty reads it only when asked.
    pub fn symbol_annotations(&mut self, u: &mut Universe) -> Result<(), String> {
        for i in 0..self.index.len() {
            if self.tag(i)? != SYMANNOT {
                continue;
            }
            let (_, end) = self.seek(i)?;
            let target = self.buf.nat()?;
            let class = self.buf.nat()?;
            let args = self.refs(end)?;
            let Some(Sym::Known(s)) = self.syms.get(&target).copied() else { continue };
            if !self.is_own(s) {
                continue;
            }
            let Ok(t) = self.ty(u, class) else { continue };
            let Some(c) = u.class_symbol(t) else { continue };
            u.annotate(s, c);
            if let Some(&arg) = args.first() {
                let string = self.string_arg(arg)?;
                u.annotate_args(s, c, vec![string]);
                if let Some(path) = self.path_arg(u, arg)? {
                    u.annotate_path(s, c, path);
                }
            }
        }
        Ok(())
    }

    /// Reads the symbol annotation argument entry `i` refers to if it is a selection or an
    /// identifier tree, such as `js.Symbol.iterator`; `None` for another one or a symbol this
    /// reader does not find.
    fn path_arg(&mut self, u: &mut Universe, i: usize) -> Result<Option<SymbolId>, String> {
        let saved = self.buf.at;
        let (tag, _) = self.seek(i)?;
        let sym = match tag == TREE && matches!(self.buf.byte()?, SELECTtree | IDENTtree) {
            true => {
                let _tpe = self.buf.nat()?;
                Some(self.buf.nat()?)
            }
            false => None,
        };
        let path = match sym.map(|s| self.sym(u, s)) {
            Some(Ok(Sym::Known(s))) => Some(s),
            _ => None,
        };
        self.buf.at = saved;
        Ok(path)
    }

    /// Reads annotation argument entry `i` if it is a string literal, as a constant or a literal
    /// tree (dotty's `readAnnotArg`).
    fn string_arg(&mut self, i: usize) -> Result<Option<String>, String> {
        let saved = self.buf.at;
        let (tag, _) = self.seek(i)?;
        let arg = match tag {
            LITERALstring => {
                let name = self.buf.nat()?;
                Some(self.name(name)?.0)
            }
            TREE if self.buf.byte()? == LITERALtree => {
                let _tpe = self.buf.nat()?;
                let constant = self.buf.nat()?;
                self.string_arg(constant)?
            }
            _ => None,
        };
        self.buf.at = saved;
        Ok(arg)
    }

    /// Reads an `ANNOTATEDtpe` body ending at `end`: its type annotated with the class of each
    /// `ANNOTINFO`, whose arguments are left out.
    pub fn annotated(&mut self, u: &mut Universe, end: usize) -> Result<TypeId, String> {
        let underlying = self.buf.nat()?;
        let annots = self.refs(end)?;
        let mut t = self.ty(u, underlying)?;
        for a in annots {
            let (tag, _) = self.seek(a)?;
            if tag != ANNOTINFO {
                return Err(format!("an annotation of tag {tag}"));
            }
            let class = self.buf.nat()?;
            let class = self.ty(u, class)?;
            t = u.types.intern(Type::Annotated(t, class));
        }
        Ok(t)
    }
}
