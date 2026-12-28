// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Signature.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Method signatures as members of a class (dotty's `Signature`) and how far two match.

use super::Erased;
use crate::tags::INLINE;
use crate::types::{Binder, NameId, Type, TypeId};
use crate::{Kind, SourceLanguage, SymbolId, Universe};

/// The binder and parameters of a value parameter clause.
pub type ParamClause = (Binder, Vec<(NameId, TypeId)>);

/// A part of a signature's parameters: a type-parameter clause's length or an erased parameter.
#[derive(Clone, PartialEq, Debug)]
pub enum ParamSig {
    TypeParams(usize),
    Param(Erased),
}

/// A method's parameter signatures and erased result type; `None` for a member that is not a
/// method (dotty's `NotAMethod`).
pub type Signature = Option<(Vec<ParamSig>, Erased)>;

/// How far two signatures match (dotty's `MatchDegree`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MatchDegree {
    No,
    Params,
    MethodNotAMethod,
    Full,
}

/// dotty's `Signature.matchDegree`.
pub fn match_degree(a: &Signature, b: &Signature) -> MatchDegree {
    fn params(s: &Signature) -> &[ParamSig] {
        s.as_ref().map_or(&[], |(p, _)| p)
    }
    if params(a) != params(b) {
        return MatchDegree::No;
    }
    match (a, b) {
        (None, None) => MatchDegree::Full,
        (Some((_, x)), Some((_, y))) if x == y => MatchDegree::Full,
        (Some(_), None) | (None, Some(_)) => MatchDegree::MethodNotAMethod,
        _ => MatchDegree::Params,
    }
}

impl Universe {
    /// The signature of member `s` as a member of `site`, erased as Scala 2 erases if `scala2`.
    pub fn signature(&mut self, site: TypeId, s: SymbolId, scala2: bool) -> Signature {
        let info = self.member_info(site, s);
        self.info_signature(info, scala2)
    }

    /// Computes the signature of method type `t`, erased as Scala 2 erases if `scala2`; `None` for
    /// any other type.
    pub fn info_signature(&mut self, mut t: TypeId, scala2: bool) -> Signature {
        if !matches!(self.ty(t), Type::Method { .. } | Type::Poly { .. }) {
            return None;
        }
        let language = if scala2 { SourceLanguage::Scala2 } else { SourceLanguage::Scala3 };
        let previous = self.set_erasure_language(language);
        let (mut parts, mut bounds, mut clauses) = (Vec::new(), Vec::new(), Vec::new());
        loop {
            match *self.ty(t) {
                Type::Poly { binder, params, result } => {
                    let params = self.params_of(params);
                    parts.push(Err(params.len()));
                    bounds.push((binder, params.iter().map(|&(_, b)| b).collect::<Vec<_>>()));
                    t = result;
                }
                Type::Method { binder, params, result, .. } => {
                    let params = self.params_of(params).to_vec();
                    parts.extend(params.iter().map(|&(_, p)| Ok(p)));
                    clauses.push((binder, params));
                    t = result;
                }
                _ => break,
            }
        }
        let mut sig = Vec::new();
        for part in parts {
            match part {
                Err(n) => sig.push(ParamSig::TypeParams(n)),
                Ok(p) if self.is_erased_param(p) => {}
                Ok(p) => {
                    let p = self.singleton_params_widened(p, &clauses);
                    let p = self.upper_bound(p, &bounds);
                    let erased = self.erase(p);
                    sig.push(ParamSig::Param(self.sig_erasure(erased)));
                }
            }
        }
        let result = self.singleton_params_widened(t, &clauses);
        let result = self.upper_bound(result, &bounds);
        let result = self.erase(result);
        let result = self.sig_erasure(result);
        self.set_erasure_language(previous);
        Some((sig, result))
    }

    /// Computes the signature of member `s` of `site` with the aliases `site` gives to the types
    /// in its info followed, as `Repr[Int]` for `String` in a class with `type Repr[X] = String`;
    /// its own type parameters erase to their bounds seen from `site`.
    pub fn dealiased_signature(&mut self, site: TypeId, s: SymbolId, scala2: bool) -> Signature {
        let info = self.member_info(site, s);
        let info = self.own_type_params_as_refs(info, s);
        let info = self.map_type(info, &mut |u, x| {
            if !matches!(u.ty(x), Type::Applied(..) | Type::Sym(Some(_), _)) {
                return None;
            }
            Some(u.normalize(x)).filter(|&n| n != x)
        });
        self.info_signature(info, scala2)
    }

    /// `info`, the type of method `s`, with its references to `s`'s type parameter symbols made
    /// references to the parameters of its polymorphic types, in order.
    fn own_type_params_as_refs(&mut self, info: TypeId, s: SymbolId) -> TypeId {
        let own = self.type_params(s);
        let mut offset = 0;
        let mut info = info;
        for (binder, n) in self.poly_binders(info) {
            let params = own.get(offset..offset + n).unwrap_or_default().to_vec();
            info = self.map_type(info, &mut |u, x| {
                let Type::Sym(None, p) = *u.ty(x) else { return None };
                let i = params.iter().position(|&q| q == p)?;
                Some(u.intern_type(Type::Param(binder, i as u32)))
            });
            offset += n;
        }
        info
    }

    /// Whether method `s` is erased as Scala 2 erases (`erasure_language`).
    pub fn erased_as_scala2(&self, s: SymbolId) -> bool {
        matches!(self.erasure_language(s), SourceLanguage::Scala2 | SourceLanguage::Scala2Pickle)
    }

    /// Determines the language whose rules erase method `s` (dotty's `SourceLanguage.apply`):
    /// Scala 2 for a method of a Scala 2 class that is neither inline nor lifted out of a term, of
    /// a pickle if read from one, Java for a Java-defined one, else the language recorded for a
    /// bridge or Scala 3.
    pub fn erasure_language(&self, s: SymbolId) -> SourceLanguage {
        let owner = self.symbol(s).owner;
        let in_scala2_class = owner.is_some_and(|o| self.symbol(o).kind == Kind::Class && self.is_scala2(o));
        if in_scala2_class && !self.symbol(s).flags.has(INLINE) && !self.is_lifted(s) {
            return match owner.is_some_and(|o| self.is_pickled(o)) {
                true => SourceLanguage::Scala2Pickle,
                false => SourceLanguage::Scala2,
            };
        }
        if self.is_java_defined(s) {
            return SourceLanguage::Java;
        }
        self.bridge_language(s).unwrap_or(SourceLanguage::Scala3)
    }
}

#[cfg(test)]
mod tests {
    use super::{Erased, MatchDegree, ParamSig, Signature, match_degree};
    use crate::defn::PrimitiveClass;

    #[test]
    fn match_degrees_as_in_dotty() {
        let int = || ParamSig::Param(Erased::Prim(&PrimitiveClass::INT));
        let method = |params: Vec<ParamSig>, result: Erased| -> Signature { Some((params, result)) };
        let f_int = method(vec![int()], Erased::Unit);
        let f_int_object = method(vec![int()], Erased::object());
        let f_long = method(vec![ParamSig::Param(Erased::Prim(&PrimitiveClass::LONG))], Erased::Unit);
        let poly = method(vec![ParamSig::TypeParams(1), int()], Erased::Unit);
        let nullary = method(vec![], Erased::Unit);
        let cases = [
            (&f_int, &f_int, MatchDegree::Full),
            (&f_int, &f_int_object, MatchDegree::Params),
            (&f_int, &f_long, MatchDegree::No),
            (&f_int, &poly, MatchDegree::No),
            (&nullary, &None, MatchDegree::MethodNotAMethod),
            (&None, &nullary, MatchDegree::MethodNotAMethod),
            (&f_int, &None, MatchDegree::No),
            (&None, &None, MatchDegree::Full),
        ];
        for (a, b, expected) in cases {
            assert_eq!(match_degree(a, b), expected, "{a:?} and {b:?}");
        }
    }
}
