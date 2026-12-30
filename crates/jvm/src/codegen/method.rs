// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeBodyBuilder.scala
//! Method bodies: loads of literals, locals, fields and objects (dotty's `genMethod`, `genLoad`).

use super::body::{Body, Operand};
use super::descriptors::{NOTHING, method_descriptor, with_receiver};
use super::{Gen, java_flags, method_name, unsupported};
use classfile::{
    ACC_ABSTRACT, ACC_BRIDGE, ACC_FINAL, ACC_NATIVE, ACC_PUBLIC, ACC_STATIC, ACC_SYNTHETIC, ClassFile,
    method_slots,
};
use lower::Result;
use names::name_kinds;
use syntax::ast::constant::Constant;
use tasty::SymbolId;
use tasty::defn::NATIVE_ANNOT;
use typer::tpd::{TNodeId, Tree};

/// How many slots the parameters of a method may take on the JVM besides `this`, `long` and
/// `double` ones two each (dotty's `MaximumJvmParameters`).
const MAX_PARAMETER_SLOTS: i32 = 254;

impl Gen<'_, '_> {
    /// Adds method `sym` defined by `dd` in the class `class_def` defines to `cf`.
    pub fn gen_method(
        &mut self,
        cf: &mut ClassFile,
        (class_def, dd): (TNodeId, TNodeId),
        sym: SymbolId,
    ) -> Result<()> {
        let Tree::DefDef { paramss, rhs, .. } = *self.l.tpd.tree(dd) else { unreachable!("a method") };
        self.check_annotations(sym, self.l.tpd.span(dd))?;
        let (mut desc, mut flags) = (method_descriptor(self.l.u, sym), java_flags(self.l, sym));
        if method_slots(&desc).0 > MAX_PARAMETER_SLOTS {
            let what = format!("a parameter list of more than {MAX_PARAMETER_SLOTS} slots on the JVM");
            return unsupported(self.l.tpd.span(dd), what);
        }
        if self.l.is_bridge(sym) {
            flags = (flags & !ACC_FINAL) | ACC_BRIDGE | ACC_SYNTHETIC;
        }
        let owner = self.l.u.symbol(sym).owner.expect("a method's owner");
        let trait_init = self.l.u.is_constructor(sym) && self.l.u.is_trait(owner);
        if trait_init {
            desc = with_receiver(&self.class_name(owner), &desc);
            flags = ACC_PUBLIC | ACC_STATIC;
        }
        let static_ = flags & ACC_STATIC != 0;
        let this_class = (!static_ || trait_init).then(|| self.class_name(owner));
        let name = method_name(self.l.u, sym);
        let params = self.l.tpd.clause_items(paramss).iter().flat_map(|&c| self.l.tpd.items(c));
        let params: Vec<TNodeId> =
            params.filter(|&&p| matches!(self.l.tpd.tree(p), Tree::ValDef { .. })).copied().collect();
        let param_syms: Vec<SymbolId> =
            params.iter().map(|&p| self.l.tpd.sym(p).expect("a parameter's symbol")).collect();
        let param_holders = match self.param_holders(sym, &param_syms) {
            Ok(holders) => holders,
            Err(what) => return unsupported(self.l.tpd.span(dd), what),
        };
        let mixed_setter = self.l.mixed_in_from(sym).is_some()
            && name.ends_with("_$eq")
            && !name.contains(name_kinds::TRAIT_SETTER_SEPARATOR);
        let erased = flags & ACC_BRIDGE != 0 || trait_init || self.l.is_lifted(sym) || mixed_setter;
        let deprecated = self.is_deprecated(sym);
        let Some(rhs) = rhs else {
            let flags = match self.l.u.is_annotated(sym, NATIVE_ANNOT) {
                true => flags | ACC_NATIVE,
                false => (flags & !(ACC_FINAL | ACC_STATIC)) | ACC_ABSTRACT,
            };
            cf.method(flags, &name, &desc, None);
            self.exceptions(cf, sym);
            self.method_attributes(cf, (sym, deprecated), &desc, &param_syms, (erased, false));
            self.emit_method_annotations(cf, sym);
            self.emit_param_annotations(cf, &param_holders);
            return Ok(());
        };
        let mut b = Body::new(&mut cf.pool, None, u16::from(!static_ || trait_init));
        b.this_class = this_class;
        b.method = Some(sym);
        if !b.bind_params(&param_syms, &desc, usize::from(trait_init)) {
            return unsupported(self.l.tpd.span(dd), "parameters other than the descriptor's on the JVM");
        }
        let result = b.result.clone();
        let unit = matches!(self.l.tpd.tree(rhs), Tree::Literal { value: Constant::Unit });
        let start = b.code.mark();
        if unit && name.contains(name_kinds::TRAIT_SETTER_SEPARATOR) {
            b.code.ret("V");
        } else {
            self.line(&mut b, rhs);
            self.method_body(&mut b, rhs, &result)?;
        }
        let this = self.this_name(sym, trait_init, static_);
        self.name_this_and_params(&mut b, start, this, &param_syms);
        let code = b.code;
        let at = cf.method_count();
        cf.method(flags, &name, &desc, Some(code));
        self.exceptions(cf, sym);
        self.method_attributes(cf, (sym, deprecated), &desc, &param_syms, (erased, trait_init));
        if !trait_init {
            self.emit_method_annotations(cf, sym);
            self.emit_param_annotations(cf, &param_holders);
        }
        let line = self.line_of(class_def);
        self.trait_forwarder(cf, (sym, flags), (&desc, &param_syms), line);
        cf.move_methods(at + 1, at);
        Ok(())
    }

    /// Generates `t` and drops its value.
    pub fn stat(&mut self, b: &mut Body, t: TNodeId) -> Result<()> {
        self.line(b, t);
        if let Tree::Apply { fun, args } = *self.l.tpd.tree(t)
            && self.is_synchronized(fun)
        {
            self.gen_synchronized(b, t, (fun, args), None)?;
            return Ok(());
        }
        self.expr_as(b, t, 0)
    }

    /// Generates `t`; returns the stack slots its value takes, those of its type if `t` does not
    /// fall through.
    pub fn expr(&mut self, b: &mut Body, t: TNodeId) -> Result<i32> {
        let at = b.code.stack();
        let mut slots = self.value(b, t)?;
        if !b.code.live() {
            slots = classfile::value_slots(&self.desc_of(t));
            b.code.set_stack(at + slots);
        }
        b.operand(at, slots, Operand::Of(t));
        Ok(slots)
    }

    fn value(&mut self, b: &mut Body, t: TNodeId) -> Result<i32> {
        self.line(b, t);
        let span = self.l.tpd.span(t);
        let sym = self.l.tpd.sym(t);
        Ok(match self.l.tpd.tree(t).clone() {
            Tree::Literal { value } => self.literal(b, &value, span),
            Tree::ClassLiteral { tpe } => self.class_literal(b, tpe),
            Tree::Typed { expr, .. } if self.desc_of(expr) == NOTHING && self.desc_of(t) != NOTHING => {
                let desc = self.desc_of(t);
                self.expr_expect(b, expr, &desc)?;
                classfile::value_slots(&desc)
            }
            Tree::Typed { expr, .. } => self.expr(b, expr)?,
            Tree::Block { stats, expr } => {
                b.code.open_block();
                for s in self.l.tpd.items(stats).to_vec() {
                    self.block_stat(b, s)?;
                }
                let slots = self.expr(b, expr)?;
                b.code.close_block();
                slots
            }
            Tree::This { .. } if let Some(c) = sym.filter(|&c| self.l.u.is_module_class(c)) => {
                self.load_module(b, c, span)?
            }
            Tree::This { .. } => self.load_this(b),
            Tree::Ident { .. } | Tree::Select { .. }
                if sym.is_some_and(|s| self.l.u.is_module(s) && !self.l.u.is_static_symbol(s)) =>
            {
                let no_args = self.l.tpd.list(&[]);
                self.apply(b, t, no_args)?
            }
            Tree::Ident { .. } | Tree::Select { .. }
                if let Some(s) = sym.filter(|&s| self.l.u.is_module(s)) =>
            {
                let class = self.l.u.module_class(s).expect("an object's class");
                self.load_module(b, class, span)?
            }
            Tree::Ident { .. }
                if let Some(&(_, slot, ref desc)) = b.locals.iter().find(|l| Some(l.0) == sym) =>
            {
                let desc = desc.clone();
                b.code.load(&desc, slot);
                super::callee::adapt_value(b, t, &desc);
                classfile::value_slots(&desc)
            }
            Tree::Select { qualifier, .. } if let Some(f) = sym.filter(|&s| !self.is_method(s)) => {
                let slots = self.field(b, f, (Some(qualifier), None), None)?;
                super::callee::adapt_value(b, t, &self.storage_descriptor(f));
                slots
            }
            Tree::Ident { .. } if let Some(f) = sym.filter(|&s| self.is_class_field(s)) => {
                let prefix = self.ident_prefix(t);
                let slots = self.field(b, f, (None, prefix), None)?;
                super::callee::adapt_value(b, t, &self.storage_descriptor(f));
                slots
            }
            Tree::Assign { lhs, rhs } => match (self.l.tpd.tree(lhs), self.l.tpd.sym(lhs)) {
                (&Tree::Select { qualifier, .. }, Some(f)) => {
                    self.field(b, f, (Some(qualifier), None), Some((rhs, t)))?
                }
                (&Tree::Ident { .. }, Some(f)) if self.is_class_field(f) => {
                    let prefix = self.ident_prefix(lhs);
                    self.field(b, f, (None, prefix), Some((rhs, t)))?
                }
                _ => match self.assign_local(b, t, (lhs, rhs))? {
                    Some(slots) => slots,
                    None => return unsupported(span, "an assignment to a variable of another method"),
                },
            },
            Tree::ValDef { rhs, .. } => self.gen_val_def(b, t, rhs)?,
            Tree::If { cond, thenp, elsep, .. } => self.gen_if(b, t, cond, thenp, elsep)?,
            Tree::WhileDo { cond, body } => self.gen_while(b, t, cond, body)?,
            Tree::Labeled { expr } => self.gen_labeled(b, t, expr)?,
            Tree::Return { expr, from } => self.gen_return(b, t, expr, from)?,
            Tree::Match { selector: Some(selector), cases, .. } => {
                self.gen_match(b, t, selector, cases, None)?
            }
            Tree::Try { expr, cases, finalizer } => self.gen_try(b, t, expr, cases, finalizer)?,
            Tree::Apply { fun, args } if self.is_synchronized(fun) => {
                let desc = self.desc_of(t);
                self.gen_synchronized(b, t, (fun, args), Some(desc))?
            }
            Tree::SeqLiteral { elems, .. } => self.array_literal(b, t, elems)?,
            Tree::TypeApply { fun, args } => self.type_test(b, t, fun, args)?,
            Tree::Apply { fun, args } => self.gen_apply(b, t, fun, args)?,
            Tree::Closure { env, meth, tpt } => self.closure(b, t, env, meth, tpt)?,
            tree => return unsupported(span, format!("{} on the JVM", typer::tpd::print::class_name(&tree))),
        })
    }

    fn is_method(&self, s: SymbolId) -> bool {
        self.l.u.symbol(s).kind == tasty::Kind::Def
    }

    fn is_class_field(&self, s: SymbolId) -> bool {
        !self.is_method(s) && self.l.u.symbol(s).owner.is_some_and(|o| self.l.u.is_class(o))
    }
}
