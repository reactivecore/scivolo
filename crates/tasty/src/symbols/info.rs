//! The declared types of symbols, decoded from their trees on first use, and the trees of their
//! right-hand sides.

use super::{ANY, FileId, Kind, SymbolId, Universe};
use crate::tags::{OPAQUE, PARAMsetter, PRIVATEqualified, PROTECTEDqualified, TEMPLATE};
use crate::types::{Decoder, Type, TypeId};
use crate::{NodeId, View, view};

impl Universe {
    /// The declared type of `sym`: a method's type, a value's type, a type member's alias or
    /// bounds, a type parameter's bounds; `Other(TEMPLATE)` for classes and packages. Under
    /// explicit nulls a JDK member's references are flexible. In the `Mixin` view, the type
    /// lowering gave `sym`, if any; in the views of lowering, its pickled type (`set_pickled_info`).
    pub fn info(&mut self, sym: SymbolId) -> TypeId {
        let view = self.phases.view;
        if view == super::SymbolView::Mixin
            && let Some(&t) = self.phases.lowered_infos.get(&sym)
        {
            return t;
        }
        if view != super::SymbolView::Typer
            && let Some(&t) = self.phases.pickled_infos.get(&sym)
        {
            return t;
        }
        let t = self.declared_info(sym);
        if !self.null_mode().explicit {
            return t;
        }
        if let Some(&n) = self.nullified_infos.get(&sym) {
            return n;
        }
        let n = self.nullified_member(sym, t);
        self.nullified_infos.insert(sym, n);
        n
    }

    fn declared_info(&mut self, sym: SymbolId) -> TypeId {
        if let Some(&t) = self.infos.get(&sym) {
            self.record_placeholder_read(sym, t);
            return t;
        }
        let (kind, tree) = (self.symbol(sym).kind, self.symbol(sym).tree);
        let t = match (kind, tree) {
            (Kind::Package | Kind::Class, _) => self.types.intern(Type::Other(TEMPLATE)),
            (_, None) => {
                let t = self.types.intern(Type::Other(TEMPLATE));
                self.record_placeholder_read(sym, t);
                t
            }
            (_, Some((file, id))) => {
                let t = self.with_decoder(file, |d| d.definition_type(id));
                let t = self.with_java_varargs(sym, t);
                let t = self.with_declared_varargs(file, t);
                let t = self.with_declared_constant(sym, file, t);
                let t = self.with_java_param_names(sym, t);
                let t = self.with_java_strings(sym, t);
                self.with_java_wildcards(sym, t)
            }
        };
        self.infos.insert(sym, t);
        t
    }

    /// Runs `f` and returns its result with the symbols, other than classes and packages, whose
    /// info it read before the info was set, as a script's member defined later in the source.
    pub fn with_placeholder_reads<R>(&mut self, f: impl FnOnce(&mut Universe) -> R) -> (R, Vec<SymbolId>) {
        let outer = self.dependencies.placeholder_reads.replace(Vec::new());
        let result = f(self);
        let reads = std::mem::replace(&mut self.dependencies.placeholder_reads, outer).unwrap_or_default();
        if let Some(outer) = &mut self.dependencies.placeholder_reads {
            outer.extend_from_slice(&reads);
        }
        (result, reads)
    }

    /// Records a read of `sym`'s info `t` if `t` is the placeholder of a symbol other than a
    /// class or package and reads are watched.
    fn record_placeholder_read(&mut self, sym: SymbolId, t: TypeId) {
        if self.dependencies.placeholder_reads.is_none()
            || matches!(self.symbol(sym).kind, Kind::Package | Kind::Class)
            || !matches!(*self.ty(t), Type::Other(TEMPLATE))
        {
            return;
        }
        if let Some(reads) = self.dependencies.placeholder_reads.as_mut()
            && !reads.contains(&sym)
        {
            reads.push(sym);
        }
    }

    /// The declared type of `sym` if it is set or decoded already.
    pub fn known_info(&self, sym: SymbolId) -> Option<TypeId> {
        self.infos.get(&sym).copied()
    }

    /// The right-hand side of method or value `sym`: its file and tree, for `inline` methods
    /// the body to expand; `None` for abstract members and symbols without TASTy.
    pub fn body(&self, sym: SymbolId) -> Option<(FileId, NodeId)> {
        let (file, id) = self.symbol(sym).tree?;
        let (ast, _) = self.file(file);
        let rhs = match view(ast, id) {
            View::DefDef { parts, .. } => parts.body.get(1).copied(),
            View::ValDef { rhs, .. } => rhs,
            _ => None,
        };
        rhs.map(|r| (file, r))
    }

    /// Determines whether `s` is a method or value member of a class read from TASTy without a
    /// right-hand side, but a constructor or the accessor of a class parameter (the `Deferred` of
    /// dotty's `normalizeFlags`).
    pub fn is_tasty_deferred(&self, s: SymbolId) -> bool {
        let sym = self.symbol(s);
        sym.tree.is_some()
            && matches!(sym.kind, Kind::Def | Kind::Val)
            && sym.owner.is_some_and(|o| self.is_class(o))
            && !self.is_constructor(s)
            && !sym.flags.has(PARAMsetter)
            && self.body(s).is_none()
    }

    /// The lower and upper bound of opaque type `sym`, when its definition states them; type
    /// lambdas of a higher-kinded one declare the variances of its parameters.
    pub fn opaque_bounds(&mut self, sym: SymbolId) -> Option<(TypeId, TypeId)> {
        let (file, id) = self.symbol(sym).tree?;
        if !self.symbol(sym).flags.has(OPAQUE) {
            return None;
        }
        let bounds = self.with_decoder(file, |d| d.opaque_bounds(id))?;
        if let Some(binder) = self.lambda(bounds.1).map(|l| l.binder) {
            let variances = self.variances(sym);
            self.declare_lambda_variances(binder, variances);
        }
        Some(bounds)
    }

    /// The upper bound of `t`, a reference to an opaque type from TASTy, applied to arguments or
    /// not, while opaque types are not elided: the one its definition states, else `Any`.
    pub fn opaque_upper(&mut self, t: TypeId) -> Option<TypeId> {
        let (tycon, args) = self.applied(t).map_or((t, None), |(c, a)| (c, Some(a.to_vec())));
        let (prefix, s) = match *self.ty(tycon) {
            Type::Sym(p, s) => (p, s),
            Type::TypeRef(..) => (None, self.referenced(tycon)?),
            _ if args.is_some() => (None, self.referenced(tycon)?),
            _ => return None,
        };
        let sym = self.symbol(s);
        if self.modes.opaques_elided || sym.kind != Kind::Type || !sym.flags.has(OPAQUE) || sym.tree.is_none()
        {
            return None;
        }
        let Some((_, hi)) = self.opaque_bounds(s) else { return Some(ANY) };
        let hi = match (prefix, self.symbol(s).owner) {
            (Some(p), Some(o)) if self.symbol(o).kind == Kind::Class => self.as_seen_from(hi, p, o),
            _ => hi,
        };
        let Some(args) = args else { return Some(hi) };
        let Some((binder, names, result)) = self.lambda(hi).map(|l| (l.binder, l.names(), l.result)) else {
            return Some(ANY);
        };
        Some(self.subst(result, binder, &names, &args))
    }

    /// The class or package `q` of `sym`'s `private[q]` or `protected[q]` (dotty's
    /// `privateWithin`).
    pub fn access_qualifier(&mut self, sym: SymbolId) -> Option<SymbolId> {
        if let Some(&q) = self.annotations.access_qualifiers.get(&sym) {
            return Some(q);
        }
        let (file, id) = self.symbol(sym).tree?;
        let (ast, _) = self.file(file);
        let mods = match view(ast, id) {
            View::TypeDef { mods, .. } | View::ValDef { mods, .. } | View::Param { mods, .. } => mods,
            View::DefDef { parts, .. } => parts.mods,
            _ => return None,
        };
        let m = *mods.iter().find(|&&m| matches!(ast.tag(m), PRIVATEqualified | PROTECTEDqualified))?;
        let q = *ast.kids(m).first()?;
        let t = self.type_at(file, q);
        self.package_of(t).or_else(|| self.class_symbol(t))
    }

    /// Gives `sym`, defined outside TASTy, the access qualifier `q`, if any.
    pub fn set_access_qualifier(&mut self, sym: SymbolId, q: Option<SymbolId>) {
        self.annotations.access_qualifiers.extend(q.map(|q| (sym, q)));
    }

    /// The type of the type, type tree or path at `id` of loaded file `file`.
    pub fn type_at(&mut self, file: FileId, id: NodeId) -> TypeId {
        self.with_decoder(file, |d| d.ty(id))
    }

    fn with_decoder<R>(&mut self, file: FileId, f: impl FnOnce(&mut Decoder) -> R) -> R {
        let jdk = self.is_jdk_file(file);
        let Universe { files, by_tree, packages, types, .. } = self;
        let loaded = super::loaded::get(files, file).decoded();
        let d = Decoder::new((file, &loaded.ast, &loaded.names), by_tree, packages, types);
        let mut d = d.with_package_this(jdk);
        f(&mut d)
    }
}
