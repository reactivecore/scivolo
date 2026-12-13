// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenExpr.scala
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenName.scala
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenStat.scala
//! Fields: a `var` per field of a class and a static getter per static one, loads and stores
//! (nscplugin's `genClassFields`, `genFieldName`, and the field cases of `genSelect` and
//! `genAssign`).

use super::Gen;
use crate::symbols::{has, is_java_field};
use crate::{Result, unsupported};
use nir::sig::{Scope, Sig};
use nir::{Attr, Defn, DefnKind, GlobalId, Op, PosId, Val, ValId};
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use tasty::SymbolId;
use tasty::tags::{MUTABLE, PRIVATE, STATIC};
use typer::tpd::{TNodeId, Tree};

impl Gen<'_, '_> {
    /// Whether `s` is a field: one `Memoize` made, a private local value, or a Java field.
    pub fn is_field(&self, s: SymbolId) -> bool {
        self.l.fields.contains_key(&s) || is_java_field(self.l.u, s)
    }

    /// A `var` for each field of class `c` with template `template`, in the order of their
    /// definitions there, then of declaration; of an object's class, the fields of the
    /// `VarHandle`s of its lazy values after those `LambdaLift` made. Panics, which refuses the
    /// class, if two have one name.
    pub fn gen_class_fields(&mut self, c: SymbolId, template: TNodeId, class_pos: PosId) -> Result<()> {
        let decls = self.l.u.decls(c).unwrap_or_default();
        let mut fields: Vec<SymbolId> = decls.into_iter().filter(|&f| self.is_field(f)).collect();
        let stats = match *self.l.tpd.tree(template) {
            Tree::Template { body, .. } => self.l.tpd.items(body).to_vec(),
            _ => Vec::new(),
        };
        let defined: Vec<SymbolId> = stats.iter().filter_map(|&s| self.l.tpd.sym(s)).collect();
        fields.sort_by_key(|f| defined.iter().position(|d| d == f).unwrap_or(usize::MAX));
        fields.retain(|&f| !self.is_scala_static_field(f));
        let names: FxHashSet<GlobalId> = fields.iter().map(|&f| self.field_name(f)).collect();
        assert_eq!(names.len(), fields.len(), "two fields of one name in {}", self.l.u.symbol(c).name);
        let lifted =
            fields.iter().take_while(|&&f| self.l.lifted.proxies.iter().any(|p| p.field == f)).count();
        for &f in &fields[..lifted] {
            self.gen_field(f, c, class_pos);
        }
        if self.is_object_class(c) {
            self.gen_lazy_handle_fields(c, class_pos)?;
        }
        for &f in &fields[lifted..] {
            self.gen_field(f, c, class_pos);
        }
        Ok(())
    }

    /// The fields of the `@static` values of the companion object of class `c`, as nscplugin
    /// generates them with the class `MoveStatics` moved them to.
    pub fn gen_companion_static_fields(&mut self, c: SymbolId, class_pos: PosId) {
        if self.l.u.is_module_class(c) {
            return;
        }
        let Some(module) = self.l.u.companion_module(c).and_then(|m| self.l.u.module_class(m)) else {
            return;
        };
        let mut decls = self.l.u.decls(module).unwrap_or_default();
        decls.retain(|&f| self.is_scala_static_field(f));
        for f in decls {
            self.gen_field(f, module, class_pos);
        }
    }

    /// Whether `f` is a field for an `@static` value.
    pub fn is_scala_static_field(&mut self, f: SymbolId) -> bool {
        self.is_field(f) && has(self.l.u, f, STATIC) && self.l.u.is_annotated(f, tasty::defn::STATIC_ANNOT)
    }

    /// A `var` for field `f` of class `c`, and a static getter if static.
    fn gen_field(&mut self, f: SymbolId, c: SymbolId, class_pos: PosId) {
        let pos = self.sym_pos(f, c);
        let pos = if pos == self.no_pos { class_pos } else { pos };
        let mutable = has(self.l.u, f, MUTABLE);
        let attrs = match () {
            _ if self.l.is_thread_safe_lazy_field(f) => vec![Attr::Volatile],
            _ if mutable => Vec::new(),
            _ => vec![Attr::Final],
        };
        let attrs = self.field_attrs(f, c, attrs);
        let info = self.l.u.info(f);
        let ty = self.value_type(info);
        let rhs = self.val(Val::Zero(ty));
        let name = self.field_name(f);
        self.defns.push(Defn { name, attrs, pos, kind: DefnKind::Var { ty, rhs } });
        if has(self.l.u, f, STATIC) {
            let getter = self.static_getter(f, c, ty, pos);
            self.defns.push(getter);
        }
    }

    pub fn field_name(&mut self, f: SymbolId) -> GlobalId {
        let owner = self.l.u.symbol(f).owner.expect("a field's class");
        let owner = self.type_name(owner);
        let scope = if has(self.l.u, f, PRIVATE) && !has(self.l.u, f, MUTABLE) {
            Scope::Private(owner)
        } else {
            Scope::Public
        };
        let id = self.local_name(f);
        self.pool.member(owner, &Sig::Field(id, scope))
    }

    /// The value of field `f` of `qual`, or of `this` for an identifier.
    pub fn gen_field_load(&mut self, t: TNodeId, f: SymbolId, qual: Option<TNodeId>) -> Result<ValId> {
        if has(self.l.u, f, STATIC) {
            return self.gen_apply_static(f, None, &[], self.l.tpd.span(t));
        }
        let ty = self.value_type(self.l.tpd.tpe(t));
        let obj = match qual {
            None if !self.is_static_module_field(f) => {
                let qual_span = self.ident_qualifier_span(t);
                let saved = self.at_span(qual_span);
                let obj = self.field_owner(f, qual, self.l.tpd.span(t));
                self.m.pos = saved;
                obj?
            }
            _ => self.field_owner(f, qual, self.l.tpd.span(t))?,
        };
        let owner = self.l.u.symbol(f).owner.expect("a field's class");
        if self.is_struct(owner) {
            return self.gen_struct_field(owner, f, obj, self.l.tpd.span(t));
        }
        let name = self.field_name(f);
        Ok(self.emit(Op::Fieldload { ty, obj, name }))
    }

    /// The object holding field `f`: `qual` if a `this`, a static object's instance, else `qual`
    /// or `this`.
    fn field_owner(&mut self, f: SymbolId, qual: Option<TNodeId>, span: Span) -> Result<ValId> {
        let owner = self.l.u.symbol(f).owner.expect("a field's class");
        match qual {
            _ if has(self.l.u, f, STATIC) => Ok(self.gen_module(owner)),
            Some(q) if matches!(self.l.tpd.tree(q), Tree::This { .. }) => self.gen_expr(q),
            _ if self.is_static_module_field(f) => Ok(self.gen_module(owner)),
            Some(q) => self.gen_expr(q),
            None => self.this_of(owner, span),
        }
    }

    /// Whether `f` is a field of a static object other than a lazy value's (dotty's
    /// `isStaticModuleField`).
    fn is_static_module_field(&self, f: SymbolId) -> bool {
        let owner = self.l.u.symbol(f).owner.expect("a field's class");
        self.l.u.is_static_module(owner) && !self.l.is_thread_safe_lazy_field(f)
    }

    /// `lhs = rhs` for a field `lhs`.
    pub fn gen_assign(&mut self, t: TNodeId, lhs: TNodeId, rhs: TNodeId) -> Result<ValId> {
        let span = self.l.tpd.span(t);
        let (qualifier, Some(f)) = (self.l.tpd.tree(lhs).clone(), self.l.tpd.sym(lhs)) else {
            return unsupported(span, "an assignment without a symbol");
        };
        let qualifier = match qualifier {
            Tree::Select { qualifier, .. } => Some(qualifier),
            _ => None,
        };
        if let Some(&slot) = self.m.env.get(&f).filter(|_| self.m.mutable.contains(&f)) {
            let saved = self.at_span(span);
            let value = self.gen_expr(rhs)?;
            let ty = self.gen_type(self.l.tpd.tpe(lhs));
            self.check_conforms(value, ty, span)?;
            let v = self.emit(Op::Varstore { slot, value });
            self.m.pos = saved;
            return Ok(v);
        }
        if !self.is_field(f) {
            return unsupported(span, "assignments through setters");
        }
        let saved = self.at_span(span);
        let obj = self.field_owner(f, qualifier, span)?;
        let ty = self.value_type(self.l.tpd.tpe(lhs));
        let value = self.gen_expr(rhs)?;
        self.check_conforms(value, ty, span)?;
        let name = self.field_name(f);
        let v = self.emit(Op::Fieldstore { ty, obj, name, value });
        self.m.pos = saved;
        Ok(v)
    }
}
