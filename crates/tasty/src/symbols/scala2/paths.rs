// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/unpickleScala2/Scala2Unpickler.scala
//! The prefixes types of a pickle are selected from (dotty's `readPrefix`).

use super::super::{Kind, SymbolId, Universe};
use super::Unpickler;
use super::format::{NOPREFIXtpe, SINGLEtpe, THIStpe, TYPEREFtpe, refused_type};
use crate::tags::OBJECT;
use crate::types::{Type, TypeId};

impl Unpickler {
    /// Determines the prefix that entry `pre` stands for, `None` if it is static: no prefix, a
    /// package's or object's `this`, an object; the `this` type of another class, the reference
    /// to a value parameter of the method type being read or to a stable value (`poly` in
    /// `poly.Case`), the type of a projection `T#X`. Refuses any other prefix.
    pub fn check_prefix(&mut self, u: &mut Universe, pre: usize) -> Result<Option<TypeId>, String> {
        let saved = self.buf.at;
        let (tag, _) = self.seek(pre)?;
        let known = match tag {
            NOPREFIXtpe => None,
            THIStpe => Some(self.known(u)?),
            SINGLEtpe => {
                let (_, r) = (self.buf.nat()?, self.buf.nat()?);
                if let Some(&param) = self.value_param_refs.get(&r) {
                    self.buf.at = saved;
                    return Ok(Some(param));
                }
                Some(self.known_at(u, r)?)
            }
            TYPEREFtpe => {
                self.buf.at = saved;
                return self.ty(u, pre).map(Some);
            }
            _ => return Err(format!("a type selected from {}", refused_type(tag))),
        };
        self.buf.at = saved;

        let Some(s) = known else { return Ok(None) };
        let (kind, object) = (u.symbol(s).kind, u.symbol(s).flags.has(OBJECT));
        match tag {
            SINGLEtpe if !object && kind != Kind::Package => {
                self.ensure_value_info(u, s)?;
                self.ty(u, pre).map(Some)
            }
            THIStpe if kind == Kind::Class && !object => {
                let class = u.types.intern(Type::Sym(None, s));
                Ok(Some(u.types.intern(Type::This(class))))
            }
            _ => Ok(None),
        }
    }

    /// Reads the type of value `s` of this pickle unless it is read or being read.
    fn ensure_value_info(&mut self, u: &mut Universe, s: SymbolId) -> Result<(), String> {
        if u.symbol(s).kind != Kind::Val || !self.is_own(s) || u.infos.contains_key(&s) {
            return Ok(());
        }
        let Some(&(i, _)) = self.entered.iter().find(|&&(_, e)| e == s) else { return Ok(()) };
        if !self.reading.insert(s) {
            return Ok(());
        }
        let info = self.header(i).and_then(|h| self.value(u, h.info));
        self.reading.remove(&s);
        u.infos.insert(s, info?);
        Ok(())
    }
}

/// Tells whether member `s` has its type, set or decoded on demand; one of a pickle being entered
/// may lack it, and `Universe::info` would fix it as unknown.
pub fn is_read(u: &Universe, s: SymbolId) -> bool {
    u.infos.contains_key(&s) || u.symbol(s).tree.is_some()
}

/// Tells whether the values path `path` goes through have their types, those of a pickle being
/// entered may lack them.
pub fn path_is_read(u: &Universe, path: TypeId) -> bool {
    match *u.types.get(path) {
        Type::Sym(prefix, s) if u.symbol(s).kind == Kind::Val && !u.symbol(s).flags.has(OBJECT) => {
            is_read(u, s) && prefix.is_none_or(|p| path_is_read(u, p))
        }
        _ => true,
    }
}
