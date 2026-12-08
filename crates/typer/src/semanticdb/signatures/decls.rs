// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/NamerOps.scala

use crate::semanticdb::proto::Message;
use crate::semanticdb::scopes::{LinkMode, Linked};
use crate::semanticdb::symbols::{SymbolNames, is_global, quoted};
use crate::semanticdb::types::{SemanticTypes, Unsupported};
use crate::typer::bean_properties::is_bean_accessor;
use crate::typer::constructor_proxies::needs_constructor_proxies;
use names::nme;
use tasty::tags::{EXPORTED, FIELDaccessor, PARAMsetter};
use tasty::{Kind, SymbolId, Universe};

/// The suffix of the names of setters.
const SETTER_SUFFIX: &str = "_=";

/// A declaration of a class's signature: a symbol of the compiler, or a constructor proxy that
/// only dotty's scope holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decl {
    Real(SymbolId),
    /// The proxy object of member class `of`, listed twice, as the object and as its class.
    ProxyObject(SymbolId),
    /// The proxy `apply` of the n-th constructor of the companion class.
    ProxyApply(usize),
    /// The proxy method of exported type alias `of`.
    ProxyAlias(SymbolId),
}

/// Lists the declarations of class `class` as dotty's scope does: without the local dummy, the
/// primary constructor after the type parameters, parameter accessors and their setters; before
/// its export forwarders the proxy objects of its member classes without companion and, of a
/// companion object without `apply` member, an `apply` per constructor of its class; after them
/// the proxies of exported classes (dotty's `addConstructorProxies`, called before and after
/// `processExports`).
fn class_decls(u: &mut Universe, class: SymbolId) -> Vec<Decl> {
    let real = real_decls(u, class);
    let exports_at = real.iter().position(|&d| u.symbol(d).flags.has(EXPORTED)).unwrap_or(real.len());
    let (own, exported) = real.split_at(exports_at);
    let mut out: Vec<Decl> = own.iter().map(|&d| Decl::Real(d)).collect();
    let taken = |u: &mut Universe, name: &str, out: &[Decl]| {
        let entered = out.iter().filter_map(|&d| if let Decl::Real(s) = d { Some(s) } else { None });
        member_exists(u, class, name, &entered.collect::<Vec<_>>())
            || out.iter().any(|&d| proxy_term_name(u, d) == Some(name))
    };

    for &d in own {
        let name = u.symbol(d).name.clone();
        if needs_constructor_proxies(u, d) && u.companion_module(d).is_none() && !taken(u, &name, &out) {
            out.push(Decl::ProxyObject(d));
        }
    }
    let linked = u.companion_class(class).filter(|_| u.is_module_class(class));
    if let Some(linked) = linked.filter(|&c| needs_constructor_proxies(u, c))
        && !taken(u, nme::APPLY, &out)
    {
        let constructors =
            real_decls(u, linked).into_iter().filter(|&d| u.symbol(d).name == nme::CONSTRUCTOR);
        out.extend(constructors.enumerate().map(|(i, _)| Decl::ProxyApply(i)));
    }

    out.extend(exported.iter().map(|&d| Decl::Real(d)));
    for &d in exported {
        let name = u.symbol(d).name.clone();
        if exports_proxied_class(u, d) && !taken(u, &name, &out) {
            out.push(Decl::ProxyAlias(d));
        }
    }
    out
}

/// Lists the declarations of class `class` the compiler has, in dotty's order, without the bean
/// accessors dotty adds after the typer.
fn real_decls(u: &Universe, class: SymbolId) -> Vec<SymbolId> {
    let mut decls: Vec<SymbolId> = u
        .symbol(class)
        .decls
        .iter()
        .copied()
        .filter(|&d| !u.symbol(d).name.starts_with(nme::LOCAL_DUMMY_PREFIX) && !is_bean_accessor(u, d))
        .collect();
    let Some(at) = decls.iter().position(|&d| u.symbol(d).name == nme::CONSTRUCTOR) else { return decls };
    let primary = decls.remove(at);
    let before = decls.iter().position(|&d| !is_param_part(u, &decls, d)).unwrap_or(decls.len());
    decls.insert(before, primary);
    decls
}

/// Determines whether a term named `name` is declared by `class`, among `own`, its declarations
/// entered so far, or by one of its base classes (dotty's `memberExists`).
fn member_exists(u: &mut Universe, class: SymbolId, name: &str, own: &[SymbolId]) -> bool {
    let is_term = |u: &Universe, d: SymbolId| u.symbol(d).name == name && !u.symbol(d).kind.is_type();
    let bases = u.linearization(class);
    own.iter().any(|&d| is_term(u, d))
        || bases
            .into_iter()
            .filter(|&b| b != class)
            .any(|b| u.decls_named(b, name).into_iter().any(|d| is_term(u, d)))
}

/// Names the term proxy `d` declares, if it is one.
fn proxy_term_name(u: &Universe, d: Decl) -> Option<&str> {
    match d {
        Decl::Real(_) => None,
        Decl::ProxyObject(of) | Decl::ProxyAlias(of) => Some(&u.symbol(of).name),
        Decl::ProxyApply(_) => Some(nme::APPLY),
    }
}

/// Determines whether `d` is an exported type alias of a class that gets constructor proxies
/// and has no companion (dotty's `needsConstructorProxies` of a type and `PhantomSymbol` of its
/// class's companion).
fn exports_proxied_class(u: &mut Universe, d: SymbolId) -> bool {
    if u.symbol(d).kind != Kind::Type || !u.symbol(d).flags.has(EXPORTED) {
        return false;
    }
    let info = u.info(d);
    let Some(mut target) = u.type_alias(info) else { return false };
    if let Some(lambda) = u.lambda(target) {
        target = lambda.result;
    }
    if let Some((tycon, _)) = u.applied(target) {
        target = tycon;
    }
    let target = u.dealias(target);
    u.class_symbol(target).is_some_and(|c| needs_constructor_proxies(u, c) && u.companion_module(c).is_none())
}

impl SemanticTypes<'_> {
    /// Lists the declarations of class `class` in a scope unless there are none, by name also
    /// its constructor proxies, by information only its symbols of the compiler.
    pub fn class_scope(&mut self, class: SymbolId) -> Result<Option<Message>, Unsupported> {
        let decls = class_decls(self.u, class);
        if self.link == LinkMode::Hardlinks {
            let real = decls
                .iter()
                .filter_map(|&d| if let Decl::Real(s) = d { Some(Linked::Real(s)) } else { None });
            return self.scope_opt(&real.collect::<Vec<_>>());
        }
        let mut names = Vec::new();
        for d in decls {
            match d {
                Decl::Real(s) => names.push(self.linked_name(Linked::Real(s))),
                _ => names.extend(proxy_names(self.u, self.names, class, d)),
            }
        }
        Ok(self.symlinks_opt(&names))
    }
}

/// Names the symbols proxy `d` of class `class` lists: global ones by `class`'s name, else new
/// local ones.
fn proxy_names(u: &mut Universe, names: &mut SymbolNames, class: SymbolId, d: Decl) -> Vec<String> {
    let (descriptor, count) = match d {
        Decl::Real(_) => return Vec::new(),
        Decl::ProxyObject(of) => (format!("{}.", quoted(&u.symbol(of).name)), 2),
        Decl::ProxyApply(0) => (format!("{}().", nme::APPLY), 1),
        Decl::ProxyApply(i) => (format!("{}(+{i}).", nme::APPLY), 1),
        Decl::ProxyAlias(of) => (format!("{}().", quoted(&u.symbol(of).name)), 1),
    };
    if !is_global(u, class) {
        return (0..count).map(|_| names.fresh_local()).collect();
    }
    let owner = names.name(u, class, None);
    vec![format!("{owner}{descriptor}"); count]
}

/// Determines whether `d` is a type parameter, a parameter accessor or the synthetic setter of one
/// among `decls`.
fn is_param_part(u: &Universe, decls: &[SymbolId], d: SymbolId) -> bool {
    let s = u.symbol(d);
    if s.kind == Kind::TypeParam || s.flags.has(PARAMsetter) {
        return true;
    }
    let Some(getter) = s.name.strip_suffix(SETTER_SUFFIX).filter(|_| s.flags.has(FIELDaccessor)) else {
        return false;
    };
    decls.iter().any(|&g| u.symbol(g).name == getter && u.symbol(g).flags.has(PARAMsetter))
}
