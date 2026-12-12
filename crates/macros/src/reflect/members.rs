// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! The members, parameters, companions and children of symbols in `quotes.reflect`.

use super::{Answer, Fallible, Refusal, unsupported};
use crate::host::Host;
use names::nme;
use tasty::tags::{CASE, CASEaccessor, ENUM, SEALED};
use tasty::{Kind, SymbolId, Type};
use typer::tpd::Tree as T;

impl Host {
    pub fn primary_constructor(&mut self, s: SymbolId) -> Option<SymbolId> {
        self.u.is_class(s).then(|| self.u.decl(s, nme::CONSTRUCTOR).ok()?.first().copied()).flatten()
    }

    pub fn case_fields(&mut self, s: SymbolId) -> Vec<SymbolId> {
        let decls = if self.u.is_class(s) { self.u.symbol(s).decls.clone() } else { Vec::new() };
        let fields = decls.into_iter().filter(|&d| {
            let d = self.u.symbol(d);
            d.kind.is_term() && d.flags.has(CASEaccessor)
        });
        fields.collect()
    }

    pub fn companion_class(&mut self, s: Option<SymbolId>) -> Option<SymbolId> {
        let s = s?;
        match self.u.symbol(s).kind {
            Kind::Package => None,
            _ if self.u.is_module(s) => self.u.module_class(s).and_then(|c| self.u.companion_class(c)),
            _ if self.u.is_module_class(s) => self.u.companion_class(s),
            Kind::Class => self.reflect().companion_module(s).and_then(|m| self.u.module_class(m)),
            _ => None,
        }
    }

    /// `methodMember(name)` for a `name`, else `methodMembers`, as `package_method_member` of a
    /// package; refused as `completed` refuses.
    pub fn method_members(&mut self, s: SymbolId, name: String) -> Fallible<Vec<SymbolId>> {
        self.completed(s)?;
        if self.u.symbol(s).kind == Kind::Package {
            return self.package_method_member(s, &name);
        }
        self.methods_of(s, (!name.is_empty()).then_some(&name))
    }

    pub fn symbol_pos(&mut self, s: SymbolId) -> Answer {
        let span = self.def_name_span(s).ok_or("Symbol.pos of a symbol defined outside the unit")?;
        self.located(span)
    }

    /// `Symbol.paramSymss`: the number of clauses, their sizes and the parameters, a method's
    /// clauses of type and value parameters, none for other symbols; a secondary constructor
    /// shares the type parameters of the primary one; a class-file method's are new on each call.
    /// Refused as `completed` refuses.
    pub fn param_symss(&mut self, s: SymbolId) -> Fallible<Vec<i32>> {
        self.completed(s)?;
        if self.u.symbol(s).kind != Kind::Def {
            return Ok(vec![0]);
        }
        let mut sizes = Vec::new();
        let mut t = self.u.info(s);
        while let Type::Poly { params, result, .. } | Type::Method { params, result, .. } = *self.u.ty(t) {
            sizes.push(self.u.params_of(params).len());
            t = result;
        }
        let is_param =
            |u: &tasty::Universe, p: SymbolId| matches!(u.symbol(p).kind, Kind::Param | Kind::TypeParam);
        let mut params = self.u.symbol(s).decls.clone();
        params.retain(|&p| is_param(&self.u, p));
        if params.is_empty() && self.u.is_java_defined(s) {
            params = self.u.classfile_params(s);
        }
        let constructor = self.u.symbol(s).name == nme::CONSTRUCTOR;
        let primary =
            self.u.symbol(s).owner.filter(|_| constructor).and_then(|c| self.primary_constructor(c));
        let primary = primary.filter(|&p| p != s);
        if let Some(primary) = primary.filter(|_| sizes.iter().sum::<usize>() > params.len()) {
            let mut shared = self.u.symbol(primary).decls.clone();
            shared.retain(|&p| self.u.symbol(p).kind == Kind::TypeParam);
            params.splice(0..0, shared);
        }
        if sizes.iter().sum::<usize>() != params.len() {
            return unsupported("Symbol.paramSymss of a method whose parameters the frontend lacks");
        }
        let head = [sizes.len() as i32].into_iter().chain(sizes.iter().map(|&n| n as i32));
        Ok(head.chain(params.iter().map(|p| p.0 as i32)).collect())
    }

    /// The methods but constructors of the class `lookup_class` gives for `s`, named `name` if
    /// given, as `members_by_name` merges them, by name in the order the names first occur in
    /// its linearization; refused for a method and as `lookup_class` refuses.
    fn methods_of(&mut self, s: SymbolId, name: Option<&str>) -> Fallible<Vec<SymbolId>> {
        let class = match self.u.symbol(s).kind {
            Kind::Def => None,
            _ => self.lookup_class(s)?,
        };
        let class = class.ok_or("Symbol.methodMembers of a symbol that is no class or object")?;
        let names = match name {
            Some(n) => vec![n.to_string()],
            None => self.member_names(class, |k| k.is_term()),
        };
        let mut found = Vec::new();
        for n in names {
            for d in self.members_by_name(class, &n, false)? {
                let sym = self.u.symbol(d);
                if sym.kind == Kind::Def && sym.name != nme::CONSTRUCTOR && sym.name != nme::TRAIT_CONSTRUCTOR
                {
                    found.push(d);
                }
            }
        }
        Ok(found)
    }

    /// `Symbol.children` of a sealed class: of a sealed Java class or Java enum, the permitted
    /// subclasses or constants of its class file; of a library class, as its TASTy names them; else as
    /// the typer answers them, after completing the classes beside it, also while the unit is
    /// typed (dotty's `SymDenotation.children`), and in a macro annotation, which cannot ask the
    /// typer, the typed classes with it as a parent in the order of their definitions, itself for
    /// an anonymous or local one; an enum's
    /// cases; none for other symbols; refused as `completed` refuses.
    pub fn children(&mut self, s: SymbolId) -> Fallible<Vec<SymbolId>> {
        self.completed(s)?;
        let flags = self.u.symbol(s).flags;
        let enum_class = flags.has(ENUM) && !flags.has(CASE);
        if let Some(children) = self.u.java_children(s) {
            return children
                .map_err(|_| Refusal::gap("Symbol.children of a Java class with a child not found or children in several Java sources"));
        }
        if !self.u.is_class(s) || !enum_class && !flags.has(SEALED) {
            return Ok(Vec::new());
        }
        if enum_class {
            return Ok(typer::sealed::enum_cases(&mut self.u, s));
        }
        if let Some(types) = self.u.decoded_children(s) {
            let symbol = |u: &mut tasty::Universe, t| match *u.ty(t) {
                Type::Sym(_, c) => Some(c),
                Type::TypeRef(..) | Type::TermRef(..) => u.resolve_ref(t),
                _ => None,
            };
            let children = types.into_iter().map(|t| symbol(&mut self.u, t));
            return children
                .collect::<Option<_>>()
                .ok_or(Refusal::gap("Symbol.children naming a type of another kind"));
        }
        if !self.annotating {
            return self.answered_children(s);
        }
        let classes: Vec<(u32, SymbolId)> = (0..self.tpd.len())
            .map(typer::tpd::TNodeId::new)
            .filter(|&t| matches!(self.tpd.tree(t), T::TypeDef { .. }))
            .filter_map(|t| Some((self.tpd.span(t).start(), self.tpd.sym(t)?)))
            .filter(|&(_, c)| self.u.is_class(c))
            .collect();
        Ok(typer::sealed::named_children(&mut self.u, s, &classes))
    }

    /// The span of the name in the definition of `s` in the unit's trees (dotty's `nameSpan`).
    fn def_name_span(&self, s: SymbolId) -> Option<syntax::ast::Span> {
        let def = (0..self.tpd.len()).map(typer::tpd::TNodeId::new).find(|&t| {
            self.tpd.sym(t) == Some(s)
                && matches!(self.tpd.tree(t), T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. })
        })?;
        let span = self.tpd.span(def);
        let name = self.u.symbol(s).name.trim_end_matches('$').len() as u32;
        span.exists().then(|| syntax::ast::Span::new(span.point(), span.point() + name, span.point()))
    }
}
