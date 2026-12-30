// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreePickler.scala
//! Types (dotty's `pickleType`, `pickleNewType`, `pickleMethodic`, `pickleConstant`).

use super::names::{param_name, qualified};
use super::{Refusal, TreePickler};
use crate::typer::capture_types::has_captures;
use tasty::tags::*;
use tasty::write::{Addr, Name};
use tasty::{Binder, ParamList, Type, TypeId};

impl TreePickler<'_> {
    fn types(&mut self, ts: &[TypeId], rich: bool) -> Result<(), Refusal> {
        ts.iter().try_for_each(|&t| self.ty(t, rich))
    }

    pub fn new_type(&mut self, t: TypeId, rich: bool, at: Addr) -> Result<(), Refusal> {
        let ty = *self.u.ty(t);
        match ty {
            Type::Applied(tycon, args) => {
                let args = self.u.types_of(args).to_vec();
                self.with_length(APPLIEDtype, &mut |p| {
                    p.ty(tycon, false)?;
                    p.types(&args, false)
                })
            }
            Type::MatchCase(pat, body) => {
                self.with_length(MATCHCASEtype, &mut |p| p.types(&[pat, body], false))
            }
            Type::Constant(..) | Type::Str(_) => self.constant(t),
            Type::Sym(prefix, s) => self.sym_ref(prefix, s),
            Type::TypeRef(prefix, name) => self.named_type(prefix, name, true),
            Type::TermRef(prefix, name) => self.named_type(prefix, name, false),
            Type::Package(p) => {
                self.package_ref(p);
                Ok(())
            }
            Type::PackageName(n) => {
                self.byte(TERMREFpkg);
                let name = qualified(self.u.name(n));
                self.name(&name);
                Ok(())
            }
            Type::This(class) => match *self.u.ty(class) {
                Type::Package(p) => {
                    self.tasty_package_this(p);
                    Ok(())
                }
                Type::PackageName(_) => Err("the this of a package the universe does not have".into()),
                _ => {
                    self.byte(THIS);
                    self.ty(class, false)
                }
            },
            Type::Super(this, sup) => self.with_length(SUPERtype, &mut |p| p.types(&[this, sup], false)),
            Type::RecThis(binder) => {
                self.note_binder(binder);
                let at = *self.binders.get(&binder).ok_or("a recursive type's this outside it")?;
                self.byte(RECthis);
                self.buf.write_ref(at);
                Ok(())
            }
            Type::Skolem(_, info) => self.ty(info, false),
            Type::Refined(parent, name, info) => self.with_length(REFINEDtype, &mut |p| {
                let name = Name::utf8(p.u.name(name));
                p.name(&name);
                p.ty(parent, false)?;
                let info = p.u.bounds_from_params(info);
                p.ty(info, true)
            }),
            Type::Rec(binder, parent) => self.within_binder(binder, at, &mut |p| {
                p.byte(RECtype);
                p.recs.push((binder, parent));
                let pickled = p.ty(parent, false);
                p.recs.pop();
                pickled
            }),
            Type::Alias(alias) => {
                let variances = self.variances(alias, false)?;
                self.with_length(TYPEBOUNDS, &mut |p| {
                    p.ty(alias, rich)?;
                    p.write_variances(&variances);
                    Ok(())
                })
            }
            Type::Bounds(lo, hi) => {
                let variances = self.variances(hi, true)?;
                self.with_length(TYPEBOUNDS, &mut |p| {
                    p.types(&[lo, hi], rich)?;
                    p.write_variances(&variances);
                    Ok(())
                })
            }
            Type::And(a, b) => self.with_length(ANDtype, &mut |p| p.types(&[a, b], rich)),
            Type::Or(a, b, _) => self.with_length(ORtype, &mut |p| p.types(&[a, b], rich)),
            Type::Flexible(hi) => self.with_length(FLEXIBLEtype, &mut |p| p.ty(hi, rich)),
            Type::ByName(result) => {
                self.byte(BYNAMEtype);
                self.ty(result, false)
            }
            Type::Lambda { binder, params, result } => {
                self.methodic(TYPELAMBDAtype, (binder, at), params, result, None)
            }
            Type::Match { bound, scrutinee, cases } => {
                let parts = [&[bound, scrutinee][..], self.u.types_of(cases)].concat();
                self.with_length(MATCHtype, &mut |p| p.types(&parts, false))
            }
            Type::Poly { binder, params, result } if rich => {
                self.methodic(POLYtype, (binder, at), params, result, None)
            }
            Type::Method { binder, params, result, implicit, contextual } if rich => {
                if self.capture_checked() && has_captures(self.u, t) {
                    self.key_by_place();
                }
                let mods = if contextual { Some(GIVEN) } else { implicit.then_some(IMPLICIT) };
                self.methodic(METHODtype, (binder, at), params, result, mods)
            }
            Type::Annotated(underlying, class) if self.is_inferred_mark(class) => {
                self.marked_type(t, underlying, class, rich)
            }
            Type::Param(binder, i) => self.param(binder, i),
            Type::Local(def, name) => {
                let (binder, i) = self
                    .params
                    .iter()
                    .filter(|(b, _)| b.0 == def.0 && b.1 < def.1)
                    .filter_map(|(&b, names)| Some((b, names.iter().position(|n| *n == name)?)))
                    .max_by_key(|(b, _)| b.1)
                    .ok_or("a parameter reference outside its binder")?;
                self.param(binder, i as u32)
            }
            Type::Annotated(parent, annot) => self.annotated(t, parent, annot),
            Type::Error => Err(super::ERROR_TYPE),
            _ => Err("a type outside the subset pickled".into()),
        }
    }

    fn methodic(
        &mut self,
        tag: u8,
        (binder, at): (Binder, Addr),
        params: ParamList,
        result: TypeId,
        modifier: Option<u8>,
    ) -> Result<(), Refusal> {
        let params = self.u.params_of(params).to_vec();
        self.params.insert(binder, params.iter().map(|&(n, _)| n).collect());
        self.open.push(binder);
        let pickled = self.within_binder(binder, at, &mut |p| {
            p.with_length(tag, &mut |p| {
                p.ty(result, true)?;
                for &(name, t) in &params {
                    p.ty(t, false)?;
                    let name = param_name(p.names, p.u.name(name));
                    p.name(&name);
                }
                modifier.into_iter().for_each(|m| p.byte(m));
                Ok(())
            })
        });
        self.open.pop();
        pickled
    }

    /// A reference to parameter `i` of the method or type lambda `binder`, outside the type of
    /// a method of a file the parameter's definition.
    fn param(&mut self, binder: Binder, i: u32) -> Result<(), Refusal> {
        self.note_binder(binder);
        if let Some(s) = self.defined_param(binder, i) {
            return self.direct_ref(s);
        }
        let at = *self.binders.get(&binder).ok_or("a parameter reference outside its binder")?;
        self.with_length(PARAMtype, &mut |p| {
            p.buf.write_ref(at);
            p.nat(i as u64);
            Ok(())
        })
    }

    /// Constant type `t` (dotty's `pickleConstant`).
    pub fn constant(&mut self, t: TypeId) -> Result<(), Refusal> {
        let (tag, bits) = match *self.u.ty(t) {
            Type::Str(_) | Type::Constant(STRINGconst, _) => {
                self.byte(STRINGconst);
                let units = self.u.str_constant(t).ok_or("a string constant of another type")?;
                self.name(&Name::utf16(&units));
                return Ok(());
            }
            Type::Constant(tag, bits) => (tag, bits),
            _ => return Err("a constant of another type".into()),
        };
        self.byte(tag);
        match tag {
            BYTEconst | SHORTconst | INTconst | LONGconst | DOUBLEconst => self.buf.buf.write_long_int(bits),
            FLOATconst => self.buf.buf.write_long_int(i64::from(bits as u32 as i32)),
            CHARconst => self.nat(bits as u64),
            CLASSconst => return self.ty(TypeId(bits as u32), false),
            _ => {}
        }
        Ok(())
    }
}
