// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//! Proxies of inline arguments, and the trees standing for bound parameters in an expansion
//! (dotty's `paramBindingDef`, and the parameter case of the inliner's tree map).

use super::expand::Expansion;
use super::{Inlining, Unsupported};
use crate::defn::INLINE_PARAM;
use crate::tpd::TreeTypeMap;
use crate::tpd::{TNodeId, Tree as T};
use names::{name_kinds, nme};
use rustc_hash::FxHashMap;
use syntax::ast::{Span, TName};
use tasty::tags::{INLINE, INLINEPROXY};
use tasty::{Flags, Kind, Symbol, SymbolId, Type, TypeId};

impl Expansion<'_, '_> {
    /// The type of a new proxy binding argument `arg` of parameter `p` of type `formal`: a value,
    /// or a method for a by-name parameter; typed by `skolem` if the call's type refers to the
    /// argument by one.
    pub fn proxy(
        &mut self,
        p: SymbolId,
        formal: TypeId,
        arg: TNodeId,
        skolem: Option<TypeId>,
    ) -> Result<TypeId, Unsupported> {
        let (arg, arg_tpe) = self.unrepeated(arg)?;
        let i = &mut *self.i;
        let by_name = i.u.by_name(formal).is_some();
        let inline = i.u.symbol(p).flags.has(INLINE) || i.is_inline_param_type(formal);
        let mut widened = i.u.widen(arg_tpe);
        let builtins = i.u.defn();
        let bottom = i.u.class_symbol(widened).is_some_and(|c| c == builtins.nothing || c == builtins.null);
        let skolem = skolem.filter(|_| !bottom);
        if let Some(sk) = skolem {
            widened = sk;
        }
        let info = if bottom {
            widened = i.u.by_name(formal).unwrap_or(formal);
            formal
        } else if by_name {
            i.u.intern_type(Type::ByName(widened))
        } else {
            widened
        };
        let mut flags = Flags::default().with(INLINEPROXY);
        if inline {
            flags = flags.with(INLINE);
        }
        let base = i.u.symbol(p).name.clone();
        let name = match inline {
            true => i.dropped_name(&base, name_kinds::INLINE_BINDER),
            false => i.fresh_name(&base, name_kinds::INLINE_BINDER),
        };
        let text = i.names.text(name).to_owned();
        let kind = if by_name { Kind::Def } else { Kind::Val };
        let name_kind = i.names.name_kind(&text);
        let s = i.u.define(Symbol {
            name: text,
            kind,
            owner: Some(self.owner),
            flags,
            target: None,
            is_extern: false,
            name_kind,
            decls: Vec::new(),
            tree: None,
        });
        i.u.set_info(s, info);
        let mut rhs = {
            let mut m =
                TreeTypeMap { old_owner: Some(self.owner), new_owner: Some(s), ..TreeTypeMap::default() };
            i.copy(&mut m, arg, &mut |_, _, _| None)?
        };
        if let Some(sk) = skolem {
            rhs = i.skolem_cast(rhs, sk)?;
        }
        if bottom && inline {
            let at = i.tpd.span(rhs);
            let tpt = i.tpd.node(T::TypeTree { inferred: false }, at.end_pos(), Some(widened), None);
            rhs = i.tpd.node(T::Typed { expr: rhs, tpt }, at.to_synthetic(), Some(widened), None);
        }
        let span = i.tpd.span(self.call);
        let tpt_span = Span::at(i.tpd.span(arg).start());
        let name = TName { name, is_type: false };
        let def = if by_name {
            let tpt = i.tpd.node(T::TypeTree { inferred: false }, tpt_span, Some(widened), None);
            let paramss = i.tpd.clauses(&[]);
            T::DefDef { name, paramss, tpt, rhs: Some(rhs) }
        } else {
            let tpt = i.tpd.node(T::TypeTree { inferred: true }, tpt_span, Some(info), None);
            T::ValDef { name, tpt, rhs: Some(rhs) }
        };
        self.bindings.push(i.tpd.node(def, span, None, Some(s)));
        Ok(i.u.intern_type(Type::Sym(None, s)))
    }

    /// Determines the value a proxy binds for argument `arg` and its type: a `Seq[T]` for the
    /// arguments of a repeated parameter `T*`.
    pub fn unrepeated(&mut self, arg: TNodeId) -> Result<(TNodeId, TypeId), Unsupported> {
        let i = &mut *self.i;
        let tpe = i.tpd.tpe(arg);
        let T::Typed { expr, .. } = *i.tpd.tree(arg) else { return Ok((arg, tpe)) };
        let Some(seq) = i.seq_of_repeated(tpe) else { return Ok((arg, tpe)) };

        match i.tpd.get(expr).tpe {
            Some(_) => {}
            None if matches!(i.tpd.tree(expr), T::SeqLiteral { .. }) => i.tpd.get_mut(expr).tpe = Some(seq),
            None => return Err(self.err("untyped repeated inline argument")),
        }
        i.spread_binding(arg, seq)
    }
}

/// The tree replacing `t` in the copied body, if `t` refers to a bound parameter: the binding's
/// singleton as an argument inlined from outside, recorded with its type in `path_types` if it
/// has one, or the type argument.
pub fn replace_param(
    i: &mut Inlining<'_>,
    binding: &FxHashMap<SymbolId, TypeId>,
    path_types: &FxHashMap<SymbolId, TypeId>,
    arg_span: &FxHashMap<SymbolId, Span>,
    t: TNodeId,
) -> Option<TNodeId> {
    if let T::TypeTree { inferred } = *i.tpd.tree(t) {
        let Type::Sym(None, s) = *i.u.ty(i.tpd.get(t).tpe?) else { return None };
        let (&bound, &path) = (binding.get(&s)?, path_types.get(&s)?);
        let tree = i.tpd.node(T::TypeTree { inferred }, i.tpd.span(t), Some(bound), None);
        i.tpd.set_path_type(tree, path);
        return Some(tree);
    }
    let T::Ident { name } = *i.tpd.tree(t) else { return None };
    let s = i.tpd.sym(t)?;
    let &bound = binding.get(&s)?;
    if i.names.text(name.name) == nme::WILDCARD {
        let sym = i.u.sym_of(bound).or_else(|| i.u.class_symbol(bound));
        return Some(i.tpd.node(T::Ident { name }, i.tpd.span(t), Some(bound), sym));
    }
    let span = *arg_span.get(&s)?;
    let inner = match name.is_type {
        true => i.tpd.node(T::TypeTree { inferred: true }, span, Some(bound), None),
        false => i.singleton(bound, span)?,
    };
    if let Some(&path) = path_types.get(&s) {
        i.tpd.set_path_type(inner, path);
    }
    if name.is_type {
        return Some(inner);
    }
    let (empty, tpe) = (i.tpd.list(&[]), i.tpd.tpe(inner));
    let inlined = T::Inlined { call: None, bindings: empty, expansion: inner };
    Some(i.tpd.node(inlined, i.tpd.span(t), Some(tpe), None))
}

impl Inlining<'_> {
    /// Whether `t` defines symbols.
    pub fn has_definitions(&self, t: TNodeId) -> bool {
        self.tpd.exists(t, |t| {
            matches!(
                self.tpd.tree(t),
                T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } | T::Bind { .. } | T::Closure { .. }
            )
        })
    }

    /// Whether `t` defines a class (a synthesized anonymous mirror).
    pub fn defines_class(&self, t: TNodeId) -> bool {
        let class = |s: Option<SymbolId>| s.is_some_and(|s| self.u.symbol(s).kind == Kind::Class);
        self.tpd.exists(t, |t| matches!(self.tpd.tree(t), T::TypeDef { .. }) && class(self.tpd.sym(t)))
    }

    /// `t` itself with the definitions owned by `old` given to `new` (dotty's `changeOwner`); the
    /// binding then shares `t` with the call the `Inlined` tree keeps, which the lowering drops.
    pub fn change_owner(&mut self, t: TNodeId, old: SymbolId, new: SymbolId) -> TNodeId {
        let mut stack = vec![t];
        while let Some(n) = stack.pop() {
            let defines = matches!(self.tpd.tree(n), T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. });
            if let Some(s) = self.tpd.sym(n).filter(|_| defines)
                && self.u.symbol(s).owner == Some(old)
            {
                self.u.move_with_block(s, new);
            }
            stack.extend(self.tpd.traversed(n));
        }
        t
    }

    /// `Seq[T]` if `t` is `<repeated>[T]` (dotty's `translateFromRepeated(toArray = false)`).
    pub fn seq_of_repeated(&mut self, t: TypeId) -> Option<TypeId> {
        let (c, args) = self.u.applied(t).map(|(c, a)| (c, a.to_vec()))?;
        if args.len() != 1
            || self.u.class_symbol(c) != Some(self.scala_member(nme::REPEATED_PARAM_CLASS, Kind::Class)?)
        {
            return None;
        }
        let seq = self.u.class_ref(crate::defn::IMMUTABLE_SEQ);
        Some(self.u.intern_applied(seq, &args))
    }

    /// Whether parameter type `p` is annotated `@InlineParam`, also inside a by-name type.
    pub fn is_inline_param_type(&mut self, p: TypeId) -> bool {
        match *self.u.ty(p) {
            Type::ByName(r) => self.is_inline_param_type(r),
            Type::Annotated(_, annot) => self.u.is_class_named(annot, INLINE_PARAM),
            _ => false,
        }
    }
}
