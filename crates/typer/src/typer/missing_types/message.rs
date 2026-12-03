// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErrors.scala

use super::{MAX_STEPS, Missing};
use crate::typer::Typer;
use tasty::tags::PRIVATE;
use tasty::{Type, TypeId};

/// The reason dotty gives when no other applies.
const MISSING_CLASS_FILE: &str = "The classfile defining the type might be missing from the classpath";

impl Typer<'_> {
    /// Shows a missing type member as dotty's `MissingType` does, with its reason.
    pub fn missing_type_message(&mut self, Missing { prefix, name }: Missing) -> String {
        let name = self.u.name(name).to_owned();
        let shown = match (*self.u.ty(prefix), self.u.widen_once(prefix)) {
            (Type::Skolem(..), _) | (_, None) => self.u.show_user(prefix),
            (_, Some(w)) => {
                let path = self.u.show_user(prefix);
                let path = path.strip_suffix(".type").unwrap_or(&path).to_owned();
                format!("({path} : {})", self.u.show_user(w))
            }
        };
        let reason = self.missing_type_reason(prefix, &name, &shown);
        format!("Cannot resolve reference to type {shown}.{name}.\n{reason}.")
    }

    /// Why `prefix`, shown as `shown`, lacks member `name` (dotty's `MissingType.reason`): `this`
    /// of a class with a self type, a member only of the self type of the prefix's class, a
    /// private member of a base class, else a missing class file.
    fn missing_type_reason(&mut self, prefix: TypeId, name: &str, shown: &str) -> String {
        let widened = self.u.widen(prefix);
        let cls = self.u.class_symbol(widened);
        let given_self = cls.and_then(|c| self.u.given_self_type(c));
        let this_with_self = match *self.u.ty(prefix) {
            Type::This(c) => self.u.class_symbol(c).is_some_and(|c| self.u.given_self_type(c).is_some()),
            _ => false,
        };
        if this_with_self {
            return format!(
                "{MISSING_CLASS_FILE}\nor the self type of {shown} might not contain all transitive dependencies"
            );
        }

        let name_id = self.u.intern_name(name);
        if let (Some(c), Some(s)) = (cls, given_self)
            && self.has_type_member(s, name_id, MAX_STEPS)
        {
            let self_shown = self.u.show_user(s);
            let cls = self.syms.described(self.u, c);
            return format!(
                "{name} exists as a member of the self type {self_shown} of {cls}\nbut it cannot be called on a receiver whose type does not extend {cls}"
            );
        }

        let bases = cls.map(|c| self.u.linearization(c)).unwrap_or_default();
        let private = bases.into_iter().any(|b| {
            self.u.decl(b, name_id).unwrap_or_default().iter().any(|&m| self.u.symbol(m).flags.has(PRIVATE))
        });
        match private {
            true => format!("{name} is a private member in a base class"),
            false => MISSING_CLASS_FILE.to_owned(),
        }
    }
}
