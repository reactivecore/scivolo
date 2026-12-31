//! Classes' parents, linearization and inherited members.

use super::{Budgets, FileId, Kind, LookupName, SymbolId, Universe};
use crate::tags::{
    APPLY, BLOCK, DEFDEF, EMPTYCLAUSE, NEW, PARAM, PRIVATE, SELECT, SELECTin, SELFDEF, SPLITCLAUSE,
    TYPEAPPLY, TYPEDEF, TYPEPARAM, VALDEF,
};
use crate::types::{Decoder, Type, TypeId};
use crate::{Ast, NodeId};
use rustc_hash::FxHashSet;

/// How many aliases and bounds `class_symbol` follows.
const MAX_ALIASES: u32 = 64;

impl Universe {
    /// The parent types of class `c`, in declaration order; `BoxedUnit`'s without
    /// `java.io.Serializable` (dotty's `adjustForBoxedUnit`), a library JDK class's as its
    /// class file gives them if they differ (`adjust_for_jdk`).
    pub fn parents(&mut self, c: SymbolId) -> Vec<TypeId> {
        if let Some(p) = self.parents.get(&c) {
            return p.clone();
        }
        let mut parents = match self.symbol(c).tree {
            Some((file, id)) if self.symbol(c).kind == Kind::Class => self.decode_parents(file, id),
            _ => Vec::new(),
        };
        self.adjust_for_boxed_unit(c, &mut parents);
        self.adjust_for_native_runtime(&mut parents);
        self.adjust_for_jdk(c, &mut parents);
        self.parents.insert(c, parents.clone());
        parents
    }

    /// Drops `java.io.Serializable` from `parents` of class `c` if it is `BoxedUnit` (dotty's
    /// `adjustForBoxedUnit`).
    pub fn adjust_for_boxed_unit(&mut self, c: SymbolId, parents: &mut Vec<TypeId>) {
        if self.full_name(c) == super::defn::BOXED_UNIT {
            parents.retain(|&p| {
                self.class_symbol(p).is_none_or(|p| self.full_name(p) != "java.io.Serializable")
            });
        }
    }

    fn decode_parents(&mut self, file: FileId, typedef: NodeId) -> Vec<TypeId> {
        let jdk = self.is_jdk_file(file);
        let Universe { files, by_tree, packages, types, .. } = self;
        let loaded = files[file.0 as usize].decoded();
        let ast = &loaded.ast;
        let Some(&template) = ast.kids(typedef).first() else { return Vec::new() };
        let d = Decoder::new((file, ast, &loaded.names), by_tree, packages, types);
        let mut d = d.with_package_this(jdk);
        let parents: Vec<Parent> = ast
            .kids(template)
            .iter()
            .copied()
            .skip_while(|&k| matches!(ast.tag(k), TYPEPARAM | PARAM | EMPTYCLAUSE))
            .take_while(|&k| !matches!(ast.tag(k), SELFDEF | SPLITCLAUSE | DEFDEF | VALDEF | TYPEDEF))
            .map(|parent| parent_type(&mut d, ast, parent))
            .collect();
        parents.into_iter().map(|p| self.parent_applied(p)).collect()
    }

    /// The type of parent `p`: its type applied to its constructor call's type arguments, but an
    /// alias of an applied type as it is, as `untpd.Tree` for `new Tree(src)` (dotty's
    /// `readParentType`); beta-reduced.
    fn parent_applied(&mut self, p: Parent) -> TypeId {
        if p.args.is_empty() || {
            let dealiased = self.dealias(p.tycon);
            self.applied(dealiased).is_some()
        } {
            return self.beta_reduced(p.tycon);
        }
        let applied = self.intern_applied(p.tycon, &p.args);
        self.beta_reduced(applied)
    }

    /// `t`, or the body of type lambda `l` with its parameters replaced if `t` is `l[args]`; `t`
    /// with `betas_exhausted` set inside `Budgets::MAX_NESTED_BETA` other reductions, as an
    /// application of an ill-kinded lambda to itself.
    pub fn beta_reduced(&mut self, t: TypeId) -> TypeId {
        let Some((tycon, args)) = self.applied(t).map(|(c, a)| (c, a.to_vec())) else { return t };
        let Some((binder, names, result)) = self.lambda(tycon).map(|l| (l.binder, l.names(), l.result))
        else {
            return t;
        };
        if self.budgets.beta_depth >= Budgets::MAX_NESTED_BETA {
            self.budgets.betas_exhausted = true;
            return t;
        }
        self.budgets.beta_depth += 1;
        let reduced = self.subst(result, binder, &names, &args);
        self.budgets.beta_depth -= 1;
        reduced
    }

    /// Class `c` and its base classes in linearization order, `c` first.
    pub fn linearization(&mut self, c: SymbolId) -> Vec<SymbolId> {
        self.linearized(c).to_vec()
    }

    /// The linearization of class `c`, computed on first use.
    fn linearized(&mut self, c: SymbolId) -> &[SymbolId] {
        if !self.linearizations.of.contains_key(&c) {
            self.linearizations.of.insert(c, Vec::new());
            let mut lin: Vec<SymbolId> = Vec::new();
            let mut seen: FxHashSet<SymbolId> = FxHashSet::default();
            for parent in self.parents(c) {
                let Some(p) = self.class_symbol(parent) else { continue };
                let plin: Vec<SymbolId> =
                    self.linearized(p).iter().copied().filter(|b| !seen.contains(b)).collect();
                seen.extend(&plin);
                lin.splice(0..0, plin);
            }
            lin.insert(0, c);
            let open: Vec<SymbolId> = lin.iter().copied().filter(|&b| self.lacks_parents(b)).collect();
            if !open.is_empty() {
                self.linearizations.without_parents.insert(c, open);
            }
            self.linearizations.of.insert(c, lin);
        }
        self.record_bases_read(c);
        &self.linearizations.of[&c]
    }

    /// Whether class `c` is `base` or derives from it.
    pub fn derives_from(&mut self, c: SymbolId, base: SymbolId) -> bool {
        c == base || self.linearized(c).contains(&base)
    }

    /// Tells whether class `c` derives from `base` or may once its parents, being typed, are
    /// known (dotty's `mayDeriveFrom`).
    pub fn may_derive_from(&mut self, c: SymbolId, base: SymbolId) -> bool {
        self.completing_parents.contains(&c) || self.derives_from(c, base)
    }

    /// The members of class `c` named `name` that `keep` accepts: those of the first class in its
    /// linearization, `c` even while it is computed, that declares any, private inherited ones out.
    pub fn member_where(
        &mut self,
        c: SymbolId,
        name: impl LookupName,
        keep: impl Fn(&Self, SymbolId) -> bool,
    ) -> Vec<SymbolId> {
        let name = name.id(self);
        let mut i = 0;
        while let Some(base) = if i == 0 { Some(c) } else { self.linearized(c).get(i).copied() } {
            i += 1;
            let found: Vec<SymbolId> = self
                .decl(base, name)
                .unwrap_or_default()
                .into_iter()
                .filter(|&m| (base == c || !self.symbol(m).flags.has(PRIVATE)) && keep(self, m))
                .collect();
            if !found.is_empty() {
                return found;
            }
        }
        Vec::new()
    }

    /// The members of class `c` named `name`.
    pub fn member(&mut self, c: SymbolId, name: impl LookupName) -> Vec<SymbolId> {
        self.member_where(c, name, |_, _| true)
    }

    /// Finds the class type `t` refers to, through aliases and upper bounds seen from their
    /// prefixes, as `List` of `u.Y[Int]` for `u: U[List]` and `trait U[X <: AnyKind] { type Y <: X }`
    /// (dotty's `classSymbol`), if the universe has it.
    pub fn class_symbol(&mut self, t: TypeId) -> Option<SymbolId> {
        self.class_symbol_within(t, MAX_ALIASES)
    }

    fn class_symbol_within(&mut self, t: TypeId, depth: u32) -> Option<SymbolId> {
        let depth = depth.checked_sub(1)?;
        let (prefix, s) = match *self.ty(t) {
            Type::Sym(p, s) => (p, s),
            Type::TypeRef(p, _) => (Some(p), self.resolve_ref(t)?),
            Type::Applied(inner, _)
            | Type::Annotated(inner, _)
            | Type::Flexible(inner)
            | Type::Alias(inner)
            | Type::Bounds(_, inner)
            | Type::Lambda { result: inner, .. } => return self.class_symbol_within(inner, depth),
            _ => return None,
        };
        match self.symbol(s).kind {
            Kind::Class => Some(s),
            Kind::Type if self.is_hidden_opaque(s) => {
                let (_, hi) = self.opaque_bounds(s)?;
                self.class_symbol_within(hi, depth).filter(|&c| c != self.defn().any)
            }
            Kind::Type | Kind::TypeParam => {
                let info = match self.visible_opaque_alias(s, prefix) {
                    Some(alias) => alias,
                    None => self.named_info(prefix, s),
                };
                self.class_symbol_within(info, depth)
            }
            _ => None,
        }
    }
}

/// A parent of a template as its tree gives it: the type of its `new` or type tree, and the type
/// arguments of its constructor call if that type is not applied.
struct Parent {
    /// The type of the `new` or of the type tree.
    tycon: TypeId,
    /// The constructor call's type arguments, as of `new C[T](x)` written `new C(x)`.
    args: Vec<TypeId>,
}

/// Reads the parent at `id`: a type tree, or the class of a constructor call such as
/// `new C[T](x)`, whose `new` or else whose type application carries the type arguments.
fn parent_type(d: &mut Decoder, ast: &Ast, id: NodeId) -> Parent {
    let id = ast.deref(id);
    let k = ast.kids(id);
    match ast.tag(id) {
        TYPEAPPLY if k.len() > 1 => {
            let fun = parent_type(d, ast, k[0]);
            if !fun.args.is_empty() || matches!(d.get(fun.tycon), Type::Applied(..)) {
                return fun;
            }
            let args: Vec<_> = k[1..].iter().map(|&a| d.ty(a)).collect();
            Parent { tycon: fun.tycon, args }
        }
        APPLY | TYPEAPPLY | SELECT | SELECTin | BLOCK if !k.is_empty() => parent_type(d, ast, k[0]),
        NEW if !k.is_empty() => Parent { tycon: d.ty(k[0]), args: Vec::new() },
        _ => Parent { tycon: d.ty(id), args: Vec::new() },
    }
}
