// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! The right-hand sides of opaque types defined outside TASTy, seen only through the `this` of
//! their owner until the lowering elides them (dotty's `opaqueAlias`, `ElimOpaque`).

use super::{Kind, SymbolId, Universe};
use crate::tags::OPAQUE;
use crate::types::{Type, TypeId};

/// How many values of singleton types and intersections `Universe::is_this_behind` follows to a
/// `this`.
const MAX_THIS_VALUES: usize = 16;

/// What comparisons see opaque types from.
#[derive(Clone, Copy)]
pub struct OpaqueView {
    /// The symbol whose definition the comparisons are made in.
    pub owner: Option<SymbolId>,
    /// Whether the right-hand sides are seen through the `this` of their owner also from outside it.
    pub through_this: bool,
}

impl OpaqueView {
    /// Makes the view of source code in the definition of `owner`: right-hand sides are seen only in
    /// their scope, as a declared type may keep the `this` of its owner outside it.
    pub fn of_source(owner: SymbolId) -> OpaqueView {
        OpaqueView { owner: Some(owner), through_this: false }
    }

    /// Makes the view of an expansion in the definition of `owner`.
    pub fn of_expansion(owner: SymbolId) -> OpaqueView {
        OpaqueView { owner: Some(owner), through_this: true }
    }
}

impl Universe {
    /// Makes comparisons see opaque types as `view` says; the previous view.
    pub fn set_opaque_view(&mut self, view: OpaqueView) -> OpaqueView {
        OpaqueView {
            owner: self.set_comparison_owner(view.owner),
            through_this: std::mem::replace(&mut self.modes.opaques_seen_through_this, view.through_this),
        }
    }

    /// Makes `owner` the symbol whose definition comparisons are made in; the previous one.
    pub fn set_comparison_owner(&mut self, owner: Option<SymbolId>) -> Option<SymbolId> {
        std::mem::replace(&mut self.dependencies.comparison_owner, owner)
    }

    /// Returns the symbol whose definition comparisons are made in.
    pub fn comparison_owner(&self) -> Option<SymbolId> {
        self.dependencies.comparison_owner
    }

    /// Returns the symbol whose definition comparisons are made in, for a result that depends
    /// on it: remembered results computed with it hold only for that owner.
    pub fn read_comparison_owner(&mut self) -> Option<SymbolId> {
        self.dependencies.owner_reads += 1;
        self.dependencies.comparison_owner
    }

    /// Sets how comparisons treat `Null`; the previous mode.
    pub fn set_null_mode(&mut self, mode: crate::NullMode) -> crate::NullMode {
        std::mem::replace(&mut self.modes.null_mode, mode)
    }

    pub fn null_mode(&self) -> crate::NullMode {
        self.modes.null_mode
    }

    /// Sets whether comparisons check a type argument's bounds or a self type (dotty's
    /// `Mode.CheckBoundsOrSelfType`); the previous setting.
    pub fn set_checks_bounds_or_self_type(&mut self, on: bool) -> bool {
        std::mem::replace(&mut self.modes.checks_bounds_or_self_type, on)
    }

    /// Tells whether comparisons check a type argument's bounds or a self type.
    pub fn checks_bounds_or_self_type(&self) -> bool {
        self.modes.checks_bounds_or_self_type
    }

    /// How many comparisons succeeded through a lifted reference (dotty's `opaquesUsed`).
    pub fn opaque_lifts(&self) -> u64 {
        self.budgets.opaque_lifts
    }

    /// Counts a comparison that succeeded through a lifted reference.
    pub fn count_opaque_lift(&mut self) {
        self.budgets.opaque_lifts += 1;
    }

    /// The object class with opaque types that encloses the comparisons and whose object
    /// `module` is (dotty's `findEnclosingThis`).
    pub fn enclosing_opaque_module(&mut self, module: SymbolId) -> Option<SymbolId> {
        if !self.is_module(module) {
            return None;
        }
        let mut from = Some(self.read_comparison_owner()?);
        let class = self.module_class(module)?;
        while let Some(s) = from.filter(|&s| self.symbol(s).kind != Kind::Package) {
            if s == class {
                return self.has_opaques(s).then_some(s);
            }
            from = self.symbol(s).owner;
        }
        None
    }

    /// Whether `s` is an opaque type read from TASTy, abstract until opaque types are elided.
    pub fn is_hidden_opaque(&self, s: SymbolId) -> bool {
        let sym = self.symbol(s);
        sym.kind == Kind::Type && sym.flags.has(OPAQUE) && sym.tree.is_some() && !self.modes.opaques_elided
    }

    /// Determines the right-hand side of the opaque type read from TASTy that `prefix` widens to,
    /// or of one side of the intersection it widens to, for selections of inline bodies, which
    /// are typed inside the scope of their opaque types.
    pub fn revealed_opaque(&mut self, prefix: TypeId) -> Option<TypeId> {
        let widened = self.widen(prefix);
        if let Type::And(a, b) = *self.ty(widened) {
            return self.revealed_opaque(a).or_else(|| self.revealed_opaque(b));
        }
        let dealiased = self.dealias(widened);
        let tycon = self.applied(dealiased).map_or(dealiased, |(c, _)| c);
        let opaque = self.referenced(tycon)?;
        let sym = self.symbol(opaque);
        if !sym.flags.has(OPAQUE) || sym.tree.is_none() {
            return None;
        }
        let revealed = self.dealias_opaque(widened);
        (revealed != dealiased).then_some(revealed)
    }

    /// Records `alias` as the right-hand side of opaque type `sym`, defined outside TASTy.
    pub fn set_opaque_alias(&mut self, sym: SymbolId, alias: TypeId) {
        self.outside.opaque_aliases.insert(sym, alias);
    }

    /// The right-hand side of opaque type `s`, defined outside TASTy, whatever the prefix.
    pub fn opaque_alias(&self, s: SymbolId) -> Option<TypeId> {
        self.outside.opaque_aliases.get(&s).copied()
    }

    /// The right-hand side of opaque type `s`, defined outside TASTy or read from it.
    pub fn opaque_rhs(&mut self, s: SymbolId) -> Option<TypeId> {
        if let Some(alias) = self.opaque_alias(s) {
            return Some(alias);
        }
        self.symbol(s).tree?;
        let info = self.info(s);
        match *self.ty(info) {
            Type::Alias(a) => Some(a),
            Type::Lambda { binder, params, result } => match *self.ty(result) {
                Type::Alias(a) => Some(self.intern_type(Type::Lambda { binder, params, result: a })),
                Type::Bounds(..) => None,
                _ => Some(info),
            },
            Type::Bounds(..) | Type::Other(_) => None,
            _ => Some(info),
        }
    }

    /// The right-hand side of opaque type `s`, defined outside TASTy, if a reference through
    /// `prefix` sees it: through the `this` of its owner or a value of that type (`self.T` for
    /// `val self: this.type` or `K & this.type`), through any prefix once elided.
    pub fn visible_opaque_alias(&mut self, s: SymbolId, prefix: Option<TypeId>) -> Option<TypeId> {
        if !self.symbol(s).flags.has(OPAQUE) {
            return None;
        }
        let alias = *self.outside.opaque_aliases.get(&s)?;
        if self.modes.opaques_elided {
            return Some(alias);
        }
        let owner = self.symbol(s).owner?;
        if !self.is_this_behind(prefix?, owner, MAX_THIS_VALUES) {
            return None;
        }
        let inside = self.modes.opaques_seen_through_this
            || self.read_comparison_owner().is_none_or(|o| self.encloses(Some(owner), o));
        inside.then_some(alias)
    }

    /// Determines whether path `t` is the `this` of class `owner` or has it as its type or as a
    /// part of the intersection its type is (`p.T` for `val p: C & this.type`), also through other
    /// values, `steps` at most.
    fn is_this_behind(&mut self, t: TypeId, owner: SymbolId, steps: usize) -> bool {
        let Some(steps) = steps.checked_sub(1) else { return false };
        if let Some(class) = self.this_of(t) {
            return self.class_symbol(class) == Some(owner);
        }
        let term = match *self.ty(t) {
            Type::And(a, b) => {
                return self.is_this_behind(a, owner, steps) || self.is_this_behind(b, owner, steps);
            }
            Type::TermRef(..) | Type::Skolem(..) => true,
            Type::Sym(_, s) => self.symbol(s).kind.is_term(),
            _ => false,
        };
        let widened = term.then(|| self.widen_once(t)).flatten();
        widened.is_some_and(|w| self.is_this_behind(w, owner, steps))
    }

    /// Determines the alias that type reference `t` stands for in a quote (dotty's
    /// `HealType.NonSpliceAlias`): that of `referenced_alias`, and for an opaque type read from
    /// TASTy, referred to through the `this` of its owner, its right-hand side, as `O` in
    /// `object M { opaque type O = Int; def tag(using Quotes) = Type.of[O] }`. `None` through
    /// another prefix: outside its scope, `M.O` stays opaque.
    pub fn quoted_alias(&mut self, t: TypeId) -> Option<TypeId> {
        if let Some(alias) = self.referenced_alias(t) {
            return Some(alias);
        }
        let (prefix, s) = match *self.ty(t) {
            Type::Sym(Some(p), s) => (p, s),
            Type::TypeRef(p, _) => (p, self.resolve_ref(t)?),
            _ => return None,
        };
        let class = self.this_of(prefix)?;
        let own = self.is_hidden_opaque(s) && self.class_symbol(class) == self.symbol(s).owner;
        own.then(|| self.opaque_rhs(s)).flatten()
    }

    /// Whether the owner of `s` declares opaque types, or is an object whose owner does so,
    /// transitively (dotty's `seesOpaques`).
    pub fn sees_opaques(&self, s: SymbolId) -> bool {
        let mut owner = self.symbol(s).owner;
        while let Some(o) = owner {
            if self.symbol(o).kind == Kind::Class && self.symbol(o).flags.has(OPAQUE) {
                return true;
            }
            if !self.is_module_class(o) {
                return false;
            }
            owner = self.symbol(o).owner;
        }
        false
    }

    /// Whether class `c` declares opaque types defined outside TASTy (dotty's `containsOpaques`).
    pub fn has_opaques(&self, c: SymbolId) -> bool {
        self.symbol(c).flags.has(OPAQUE)
            && self.symbol(c).decls.iter().any(|&d| {
                let s = self.symbol(d);
                s.kind == Kind::Type && s.tree.is_none() && s.flags.has(OPAQUE)
            })
    }

    /// Whether `inner` is `outer` or owned by it, transitively.
    fn encloses(&self, outer: Option<SymbolId>, inner: SymbolId) -> bool {
        let mut s = Some(inner);
        while let Some(x) = s {
            if Some(x) == outer {
                return true;
            }
            s = self.symbol(x).owner;
        }
        false
    }

    /// What a reference to opaque type `s`, defined outside TASTy, through `prefix` stands for
    /// as an instance of a class: its right-hand side if visible, else its upper bound.
    pub fn opaque_underlying(&mut self, s: SymbolId, prefix: Option<TypeId>) -> Option<TypeId> {
        if let Some(alias) = self.visible_opaque_alias(s, prefix) {
            return Some(alias);
        }
        self.outside.opaque_aliases.get(&s)?;
        let info = self.info(s);
        let (_, hi) = self.bounds(info)?;
        Some(match (prefix, self.symbol(s).owner) {
            (Some(p), Some(owner)) => self.as_seen_from(hi, p, owner),
            _ => hi,
        })
    }
}
