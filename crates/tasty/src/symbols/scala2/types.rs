// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/unpickleScala2/Scala2Unpickler.scala
//! The types of a pickle (dotty's `readType`): references to classes, type parameters, type
//! members, objects and the parameter classes, applied types, bounds and constants, dispatching
//! lambdas, refinements, existentials and annotated types.

use super::super::defn::{IMMUTABLE_SEQ, PSEUDO_UNION, REPEATED_ANNOT};
use super::super::{Kind, SymbolId, Universe};
use super::classes::is_inner;
use super::format::*;
use super::paths::{is_read, path_is_read};
use super::{Sym, Unpickler};
use crate::tags::{MUTABLE, OBJECT};
use crate::types::{Type, TypeId};

impl Unpickler {
    /// Reads type entry `i`; refuses super types, the singleton type of a variable or method, and a
    /// type constructor applied to fewer or more arguments than it takes.
    pub fn ty(&mut self, u: &mut Universe, i: usize) -> Result<TypeId, String> {
        let saved = self.buf.at;
        let (tag, end) = self.seek(i)?;
        let t = match tag {
            NOPREFIXtpe => Type::NoPrefix,
            THIStpe => {
                let s = self.known(u)?;
                let class = u.types.intern(Type::Sym(None, s));
                Type::This(class)
            }
            SINGLEtpe => {
                let (pre, r) = (self.buf.nat()?, self.buf.nat()?);
                if let Some(&param) = self.value_param_refs.get(&r) {
                    self.buf.at = saved;
                    return Ok(param);
                }
                let prefix = self.check_prefix(u, pre)?;
                let s = self.known_at(u, r)?;
                let sym = u.symbol(s);
                let value = sym.kind == Kind::Val && !sym.flags.has(OBJECT) && !sym.flags.has(MUTABLE);
                if sym.kind != Kind::Package && !sym.flags.has(OBJECT) && !value {
                    return Err("a singleton type of a variable or method".into());
                }
                Type::Sym(prefix.filter(|_| value), s)
            }
            CONSTANTtpe => {
                let c = self.buf.nat()?;
                self.constant(u, c)?
            }
            TYPEREFtpe => return self.type_ref(u, end).inspect(|_| self.buf.at = saved),
            TYPEBOUNDStpe => {
                let (lo, hi) = (self.buf.nat()?, self.buf.nat()?);
                Type::Bounds(self.ty(u, lo)?, self.ty(u, hi)?)
            }
            POLYtpe => {
                let res = self.buf.nat()?;
                let params = self.refs(end)?;
                return self.type_lambda(u, res, &params).inspect(|_| self.buf.at = saved);
            }
            REFINEDtpe => return self.refined(u, end).inspect(|_| self.buf.at = saved),
            EXISTENTIALtpe => return self.existential(u, end).inspect(|_| self.buf.at = saved),
            ANNOTATEDtpe => return self.annotated(u, end).inspect(|_| self.buf.at = saved),
            _ => return Err(refused_type(tag)),
        };
        self.buf.at = saved;
        Ok(u.types.intern(t))
    }

    /// Reads the symbol the buffer refers to next, one of the universe.
    pub fn known(&mut self, u: &mut Universe) -> Result<SymbolId, String> {
        let r = self.buf.nat()?;
        self.known_at(u, r)
    }

    /// Reads the symbol of entry `r`, one of the universe.
    pub fn known_at(&mut self, u: &mut Universe, r: usize) -> Result<SymbolId, String> {
        match self.sym(u, r)? {
            Sym::Known(s) => Ok(s),
            Sym::Param => Err("a dependent method type".into()),
            _ => Err("a reference to a symbol not read".into()),
        }
    }

    /// Reads a `TYPEREFtpe` body ending at `end`: a type parameter of a method in scope, or a
    /// class, alias or class type parameter, applied to the arguments that follow (`applied_ref`),
    /// or a member of a refinement.
    fn type_ref(&mut self, u: &mut Universe, end: usize) -> Result<TypeId, String> {
        let pre = self.buf.nat()?;
        let sym = self.buf.nat()?;
        let args = self.refs(end)?;
        let args = args.into_iter().map(|a| self.type_arg(u, a)).collect::<Result<Vec<_>, _>>()?;
        self.check_not_bound(sym)?;
        if let Some(&t) = self.params.get(&sym) {
            return Ok(if args.is_empty() { t } else { u.types.intern_applied(t, &args) });
        }
        match (self.sym(u, sym)?, &args[..]) {
            (Sym::ByName, &[arg]) => return Ok(u.types.intern(Type::ByName(arg))),
            (Sym::Repeated, &[arg]) => {
                let seq = u.class_ref(IMMUTABLE_SEQ);
                let seq = u.types.intern_applied(seq, &[arg]);
                let repeated = u.class_ref(REPEATED_ANNOT);
                return Ok(u.types.intern(Type::Annotated(seq, repeated)));
            }
            (Sym::ByName | Sym::Repeated, _) => return Err("a parameter class without its argument".into()),
            _ => {}
        }
        if self.tag(pre)? == REFINEDtpe || self.tag(pre)? == SINGLEtpe && self.is_refinement_member(sym)? {
            return self.refinement_select(u, pre, sym, &args);
        }
        let this = self.check_prefix(u, pre)?;
        let mut s = self.known_type(u, sym)?;
        if self.is_own(s) && u.symbol(s).kind == Kind::Type {
            self.ensure_type_info(u, s)?;
            s = self.known_type(u, sym)?;
        }
        if let &[a, b] = &args[..]
            && u.full_name(s) == PSEUDO_UNION
        {
            return Ok(u.types.intern(Type::Or(a, b, false)));
        }
        self.applied_ref(u, this, s, &args)
    }

    /// Builds the reference to class, type member or type parameter `s` selected from prefix
    /// `this`, applied to `args`; an alias is followed, but not before it and the values it is
    /// selected from have their types. Refuses a class that is no inner one selected from a value
    /// parameter, a class applied to a wrong number of arguments and a wildcard argument of an
    /// alias not followed.
    fn applied_ref(
        &mut self,
        u: &mut Universe,
        this: Option<TypeId>,
        s: SymbolId,
        args: &[TypeId],
    ) -> Result<TypeId, String> {
        let from_param = this.is_some_and(|p| matches!(u.types.get(p), Type::Param(..)));
        if from_param && u.symbol(s).kind != Kind::Type && !is_inner(u, s) {
            return Err("a dependent method type".into());
        }
        let prefix = this.filter(|_| u.symbol(s).kind == Kind::Type || is_inner(u, s));
        let tycon = u.types.intern(Type::Sym(prefix, s));
        let t = if args.is_empty() { tycon } else { u.types.intern_applied(tycon, args) };
        if u.symbol(s).kind == Kind::Type {
            let read = is_read(u, s) && this.is_none_or(|p| path_is_read(u, p));
            return match args.iter().any(|&a| u.bounds(a).is_some()) {
                true if !read => Err("a path-dependent type".into()),
                true => self.wildcard_alias(u, tycon, args),
                false if !read => Ok(t),
                false => Ok(u.dealias(t)),
            };
        }
        let arity = u.type_params(s).len();
        if u.symbol(s).kind == Kind::TypeParam || args.is_empty() {
            return Ok(t);
        }
        if arity != args.len() {
            return Err(format!(
                "`{}` applied to {} of its {arity} type arguments",
                u.full_name(s),
                args.len()
            ));
        }
        Ok(t)
    }

    /// The symbol type reference entry `i` names: a class, type member or type parameter.
    fn known_type(&mut self, u: &mut Universe, i: usize) -> Result<SymbolId, String> {
        let s = match self.sym(u, i)? {
            Sym::Known(s) => s,
            Sym::Param => return Err("a dependent method type".into()),
            _ => return Err(format!("a reference to `{}`, a symbol not read", self.header(i)?.name)),
        };
        if !matches!(u.symbol(s).kind, Kind::Class | Kind::Type | Kind::TypeParam) {
            return Err(format!("a type reference to term `{}`", u.full_name(s)));
        }
        Ok(s)
    }

    /// The entry references from the buffer up to `end`.
    pub fn refs(&mut self, end: usize) -> Result<Vec<usize>, String> {
        let mut refs = Vec::new();
        while self.buf.at < end {
            refs.push(self.buf.nat()?);
        }
        Ok(refs)
    }
}
