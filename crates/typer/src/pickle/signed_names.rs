// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Signature.scala
//! Methods' signed names: their parameter and result types as qualified class names.

use super::names::{local_name, package_name};
use super::{Refusal, TreePickler};
use crate::signatures::{
    constructor_results_in_class, info_params_sig, info_result_sig, params_sig, result_sig, seen_params_sig,
};
use crate::tpd::print::symbols::full_name;
use syntax::names::Names;
use tasty::tags::OBJECT;
use tasty::write::{Name, ParamSig};
use tasty::{Kind, SymbolId, TypeId, Universe};

/// The name of a class in a signature, `full` its full name: qualified, a module class's as an
/// `OBJECTCLASS` name, each array dimension a `[]` on the last part; `names` those of the unit.
fn sig_type_name(u: &mut Universe, names: &Names, full: &str) -> Result<Name, Refusal> {
    let base = full.trim_end_matches("[]");
    let arrays = &full[base.len()..];
    if let Some((pkg, name)) = base.rsplit_once('.')
        && arrays.is_empty()
        && let Some(p) = u.package(pkg)
        && let Some(c) = member_class(u, p, name)
    {
        return Ok(class_sig_name(u, names, c));
    }
    let (module, base) = match base.strip_suffix('$') {
        Some(b) => match is_module_class(u, base) {
            Ok(module) => (module, if module { b } else { base }),
            Err(why) => match nested_class(u, base).filter(|_| arrays.is_empty()) {
                Some(c) => return Ok(class_sig_name(u, names, c)),
                None => return Err(why),
            },
        },
        None => (false, base),
    };
    let path = format!("{base}{arrays}");
    let parts: Vec<&str> = path.split('.').collect();
    let mut name: Option<Name> = None;
    for (i, part) in parts.iter().enumerate() {
        let object = i + 1 < parts.len() && part.len() > 1 && part.ends_with('$');
        let part = Name::utf8(if object { &part[..part.len() - 1] } else { part });
        let qualified = match name {
            Some(q) => Name::Qualified(Box::new(q), Box::new(part)),
            None => part,
        };
        name = Some(if object { Name::ObjectClass(Box::new(qualified)) } else { qualified });
    }
    let name = name.expect("a name");
    Ok(if module { Name::ObjectClass(Box::new(name)) } else { name })
}

/// The class a member of a class declared in `owner` that binary name `name` names, e.g.
/// `Tuple$package$EmptyTuple$`.
fn member_class(u: &mut Universe, owner: SymbolId, name: &str) -> Option<SymbolId> {
    let class = |u: &mut Universe, o, n: &str| {
        let decls = u.decl(o, n).ok()?;
        decls.into_iter().find(|&s| u.symbol(s).kind == Kind::Class)
    };
    name.match_indices('$').map(|(k, _)| k + 1).filter(|&k| k > 1 && k < name.len()).find_map(|k| {
        let outer = class(u, owner, &name[..k])?;
        class(u, outer, &name[k..]).or_else(|| member_class(u, outer, &name[k..]))
    })
}

/// Whether the class of full name `full`, which ends in `$`, is a module class.
fn is_module_class(u: &mut Universe, full: &str) -> Result<bool, Refusal> {
    let (pkg, name) = full.rsplit_once('.').unwrap_or(("", full));
    let p = u.package(pkg).ok_or("a signature naming a class outside a package")?;
    let decls = u.decl(p, name).map_err(|_| "a signature naming an unknown class")?;
    let class = decls.into_iter().find(|&s| u.symbol(s).kind == Kind::Class);
    let class = class.ok_or("a signature naming an unknown class")?;
    Ok(u.symbol(class).flags.has(OBJECT))
}

/// The class of full name `full` nested in a class of a package, if it is one.
fn nested_class(u: &mut Universe, full: &str) -> Option<SymbolId> {
    let dots: Vec<usize> = full.match_indices('.').map(|(i, _)| i + 1).collect();
    let mut starts = dots.into_iter().rev().chain([0]);
    let (pkg, rest) = starts.find_map(|i| Some((u.package(full[..i].trim_end_matches('.'))?, &full[i..])))?;
    let ends = (1..=rest.len()).filter(|&i| i == rest.len() || matches!(rest.as_bytes()[i], b'.' | b'$'));
    let ends: Vec<usize> = ends.chain((1..rest.len()).filter(|&i| rest.as_bytes()[i - 1] == b'$')).collect();
    let mut todo: Vec<SymbolId> = Vec::new();
    for i in ends {
        let decls = u.decls_named(pkg, &rest[..i]);
        todo.extend(decls.into_iter().filter(|&c| u.is_class(c)));
    }
    while let Some(c) = todo.pop() {
        let members = u.decls(c).unwrap_or_default();
        for m in members.into_iter().filter(|&m| u.is_class(m)) {
            let names = [full_name(u, m), u.binary_name(m)];
            if names.iter().any(|n| n == full) {
                return Some(m);
            }
            if names.iter().any(|n| full.starts_with(n.as_str())) {
                todo.push(m);
            }
        }
    }
    None
}

/// The name of class `c` in a signature (dotty's `fullNameSeparated(QualifiedName)`): a `_$` for
/// each term between it and its enclosing class, a module class's as an `OBJECTCLASS` name; of a
/// derived name the innermost simple name qualified.
fn class_sig_name(u: &Universe, names: &Names, c: SymbolId) -> Name {
    let sym = u.symbol(c);
    let module = sym.kind == Kind::Class && sym.flags.has(OBJECT);
    let name = match sym.name.strip_suffix('$') {
        Some(n) if module => Name::utf8(n),
        _ if sym.name_kind.is_derived() => local_name(u, names, c),
        _ => Name::utf8(&sym.name),
    };
    let mut fill = String::new();
    let mut encl = sym.owner;
    while let Some(e) = encl.filter(|&e| !matches!(u.symbol(e).kind, Kind::Class | Kind::Package)) {
        fill.push_str(names::name_kinds::TERM_FILLER);
        encl = u.symbol(e).owner;
    }
    let name = innermost_qualified(name, &mut |simple| {
        let last = Box::new(Name::utf8(&format!("{fill}{simple}")));
        match encl.filter(|&e| e != u.root()) {
            Some(e) if u.symbol(e).kind == Kind::Package => {
                Name::Qualified(Box::new(package_name(u, e)), last)
            }
            Some(e) => Name::Qualified(Box::new(class_sig_name(u, names, e)), last),
            None => *last,
        }
    });
    if module { Name::ObjectClass(Box::new(name)) } else { name }
}

/// `name` with its innermost simple name replaced by `qualify` of it (dotty's `Name.replace`).
fn innermost_qualified(name: Name, qualify: &mut dyn FnMut(&str) -> Name) -> Name {
    match name {
        Name::Unique { under, sep, num } => {
            Name::Unique { under: Box::new(innermost_qualified(*under, qualify)), sep, num }
        }
        Name::Utf8(simple) => qualify(&simple),
        other => other,
    }
}

impl TreePickler<'_> {
    /// The name of `s`, signed if `signed` and `s` is a method (dotty's `pickleNameAndSig`).
    pub fn signed_name(&mut self, s: SymbolId, signed: bool) -> Result<(), Refusal> {
        let result = if signed { result_sig(self.u, s) } else { None };
        let Some(result) = result else {
            let orig = self.ref_name(s);
            self.name(&orig);
            return Ok(());
        };
        let params = params_sig(self.u, s);
        self.name_with_sig(s, &params, &result)
    }

    /// The name of `s` signed as dotty signs the reference `prefix.s`, its parameters and result as
    /// seen from `prefix`: `String` for the `A` of `trait G[A] { def f(x: A): A }` where `prefix`
    /// is a `G[String]`.
    pub fn name_signed_from(&mut self, prefix: TypeId, s: SymbolId) -> Result<(), Refusal> {
        if result_sig(self.u, s).is_none() || self.u.package_of(prefix).is_some() {
            return self.signed_name(s, true);
        }
        let info = self.u.member_info(prefix, s);
        let Some(result) = info_result_sig(self.u, info, Some(s)) else { return self.signed_name(s, true) };
        let params = seen_params_sig(self.u, s, info);
        self.name_with_sig(s, &params, &result)
    }

    /// The name of `s` signed with the signature of refined method type `info` (the signature of
    /// dotty's `isRefinedMethod` denotation).
    pub fn refined_signed_name(&mut self, s: SymbolId, info: TypeId) -> Result<(), Refusal> {
        let result = info_result_sig(self.u, info, None).ok_or("a refinement that is no method")?;
        let params = info_params_sig(self.u, info);
        self.name_with_sig(s, &params, &result)
    }

    /// Writes `name`, of a refinement member without a symbol (a polymorphic function's
    /// `apply`), signed with the signature of its method type `info`.
    pub fn refined_signed_text(&mut self, name: Name, info: TypeId) -> Result<(), Refusal> {
        let result = info_result_sig(self.u, info, None).ok_or("a refinement that is no method")?;
        let params = info_params_sig(self.u, info);
        let params = self.param_sigs(&params)?;
        let result = Box::new(sig_type_name(self.u, self.names, &result)?);
        self.name(&Name::Signed { orig: Box::new(name.clone()), target: Box::new(name), result, params });
        Ok(())
    }

    fn param_sigs(&mut self, params: &[String]) -> Result<Vec<ParamSig>, Refusal> {
        let sig = |p: &String| match p.parse() {
            Ok(n) => Ok(ParamSig::TypeParams(n)),
            Err(_) => sig_type_name(self.u, self.names, p).map(ParamSig::Term),
        };
        params.iter().map(sig).collect()
    }

    fn name_with_sig(&mut self, s: SymbolId, params: &[String], result: &str) -> Result<(), Refusal> {
        let orig = self.ref_name(s);
        let params = self.param_sigs(params)?;
        let target = match (self.accessor_targets.get(&s), &self.u.symbol(s).target) {
            (Some(t), _) => t.clone(),
            (None, Some(t)) => Name::utf8(t),
            (None, None) => orig.clone(),
        };
        let class = self.u.symbol(s).owner.filter(|_| self.u.is_constructor(s));
        let result = match class.filter(|&c| constructor_results_in_class(self.u, c)) {
            Some(class) => Box::new(class_sig_name(self.u, self.names, class)),
            None => Box::new(sig_type_name(self.u, self.names, result)?),
        };
        self.name(&Name::Signed { orig: Box::new(orig), target: Box::new(target), result, params });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::sig_type_name;
    use syntax::names::Names;
    use tasty::tags::OBJECT;
    use tasty::write::Name;
    use tasty::{Flags, Kind, Symbol, SymbolId, Universe};

    fn define(u: &mut Universe, name: &str, kind: Kind, owner: SymbolId) -> SymbolId {
        let flags = Flags::default();
        let (target, tree, decls) = (None, None, Vec::new());
        u.define(Symbol {
            name: name.into(),
            kind,
            owner: Some(owner),
            flags,
            target,
            is_extern: false,
            name_kind: tasty::NameKind::Simple,
            decls,
            tree,
        })
    }

    fn qualified(prefix: Name, last: &str) -> Name {
        Name::Qualified(Box::new(prefix), Box::new(Name::utf8(last)))
    }

    #[test]
    fn class_names_in_signatures_as_dotty_s_sig_names() {
        let mut u = Universe::empty();
        let p = u.enter_package("p");
        let outer = define(&mut u, "Outer", Kind::Class, p);
        define(&mut u, "Inner", Kind::Class, outer);
        define(&mut u, "C", Kind::Class, p);
        let o = define(&mut u, "O$", Kind::Class, p);
        u.set_flags(o, Flags::default().with(OBJECT));
        define(&mut u, "I", Kind::Class, o);
        let p_name = || Name::utf8("p");
        let o_name = || Name::ObjectClass(Box::new(qualified(p_name(), "O")));
        let dotty = [
            ("p.C", qualified(p_name(), "C")),
            ("p.C[]", qualified(p_name(), "C[]")),
            ("p.C[][]", qualified(p_name(), "C[][]")),
            ("p.O$", o_name()),
            ("p.Outer.Inner", qualified(qualified(p_name(), "Outer"), "Inner")),
            ("p.O$.I", qualified(o_name(), "I")),
            ("p.O$I", qualified(o_name(), "I")),
            ("a.b$.C", qualified(Name::ObjectClass(Box::new(qualified(Name::utf8("a"), "b"))), "C")),
        ];
        let names = Names::default();
        for (full, expected) in dotty {
            assert_eq!(sig_type_name(&mut u, &names, full), Ok(expected), "{full}");
        }
        assert!(sig_type_name(&mut u, &names, "p.Missing$").is_err());
    }
}
