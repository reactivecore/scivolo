//! The parameters of JDK methods: their names, which the JDK's class files lack, `x$0`, `x$1`, …
//! as dotty names them, and the empty clause of a method javalib declares without one.

use super::defn::ANNOTATION;
use super::{Kind, SymbolId, Universe};
use crate::tags::SYNTHETIC;
use crate::types::{Type, TypeId};
use names::nme;

/// The class of the object `System`.
const SYSTEM_OBJECT: &str = "java.lang.System$";

/// The static fields of `System`, which javalib declares as methods.
const SYSTEM_FIELDS: [&str; 3] = ["in", "out", "err"];

impl Universe {
    /// Type `t` of method `def` with its term parameters named by position, or an empty clause if it
    /// has none, if `def` is a member of a Java class of a `java.*` or `javax.*` package, but the
    /// constructor of an annotation class, whose parameters are its elements, as
    /// `@SuppressWarnings(value = ...)`.
    pub fn with_java_param_names(&mut self, def: SymbolId, t: TypeId) -> TypeId {
        let Some(owner) = self.symbol(def).owner else { return t };
        let class = self.full_name(owner);
        let jdk = class.starts_with("java.") || class.starts_with("javax.");
        if self.symbol(def).kind != Kind::Def || !jdk || !self.may_be_java(owner) {
            return t;
        }
        if self.symbol(def).name == nme::CONSTRUCTOR && self.is_annotation_class(owner) {
            return t;
        }
        let t = self.positional_params(t);
        let name = self.symbol(def).name.as_str();
        let field = class == SYSTEM_OBJECT && SYSTEM_FIELDS.contains(&name);
        if field || self.symbol(def).flags.has(SYNTHETIC) { t } else { self.with_clause(t) }
    }

    /// Method type `t` with an empty parameter clause if it has none, as Java methods have:
    /// `Vector.capacity`, which javalib declares `def capacity: Int`, is `capacity(): Int`.
    fn with_clause(&mut self, t: TypeId) -> TypeId {
        match *self.ty(t) {
            Type::Poly { binder, params, result } => {
                let result = self.with_clause(result);
                self.intern_type(Type::Poly { binder, params, result })
            }
            Type::Method { .. } => t,
            _ => {
                let binder = self.fresh_binder();
                self.intern_method(binder, &[], t, false, false)
            }
        }
    }

    /// Whether class `c` derives from `scala.annotation.Annotation`.
    fn is_annotation_class(&mut self, c: SymbolId) -> bool {
        self.linearization(c).into_iter().any(|b| self.full_name(b) == ANNOTATION)
    }

    fn positional_params(&mut self, t: TypeId) -> TypeId {
        match *self.ty(t) {
            Type::Poly { binder, params, result } => {
                let result = self.positional_params(result);
                self.intern_type(Type::Poly { binder, params, result })
            }
            Type::Method { binder, params, result, implicit, contextual } => {
                let params: Vec<_> = self
                    .params_of(params)
                    .to_vec()
                    .into_iter()
                    .enumerate()
                    .map(|(i, (_, p))| (self.intern_name(&format!("x${i}")), p))
                    .collect();
                let result = self.positional_params(result);
                self.intern_method(binder, &params, result, implicit, contextual)
            }
            _ => t,
        }
    }
}
