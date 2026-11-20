//! The bodies of a TASTy file's members that are not read: each replaced by a throw of the
//! reason it is refused.

use super::{Refusal, Unpickler};
use crate::defn::type_ref;
use crate::tpd::{Build, TNodeId, Tree as T};
use syntax::ast::constant::Constant;
use syntax::ast::{Span, TName};
use tasty::{Kind, SymbolId, Type};

/// The class whose instance a refused body throws.
const INTERNAL_ERROR: &str = "java.lang.InternalError";

/// The prefix of the message a refused body throws, which the macro VM reports as a refusal.
pub const UNSUPPORTED_PREFIX: &str = "scivolo: unsupported: ";

/// A member whose body is replaced by a throw.
#[derive(Clone, Copy, Debug)]
pub struct Stubbed {
    pub member: SymbolId,
    pub reason: Refusal,
}

impl Unpickler<'_> {
    /// `rhs`, the body of member `member` read, or a throw of its refusal if it is refused and
    /// a whole file is read; refused as `rhs` is otherwise.
    pub fn body_or_stub(
        &mut self,
        member: SymbolId,
        rhs: Result<Option<TNodeId>, Refusal>,
    ) -> Result<Option<TNodeId>, Refusal> {
        let is_member = self.u.symbol(member).owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Class);
        match rhs {
            Err(reason) if is_member && self.stubs.is_some() => {
                self.stubs.as_mut().expect("stubs").push(Stubbed { member, reason });
                let full = self.u.full_name(member);
                Ok(Some(self.throw_unsupported(&format!("{reason} ({full})"))?))
            }
            rhs => rhs,
        }
    }

    /// `throw new java.lang.InternalError("scivolo: unsupported: <reason>")`.
    fn throw_unsupported(&mut self, reason: &str) -> Result<TNodeId, Refusal> {
        let class = self.class_symbol(INTERNAL_ERROR)?;
        let string = self.u.defn().string;
        let ctor = self.u.decls_named(class, names::nme::CONSTRUCTOR).into_iter().find(|&c| {
            let info = self.u.info(c);
            let params = self.u.method(info).map(|m| m.param_types()).unwrap_or_default();
            let is_string = |u: &tasty::Universe, p| match u.type_ref(p) {
                Some((_, name)) => u.name(name) == "String",
                None => u.sym_of(p) == Some(string),
            };
            matches!(params[..], [p] if is_string(self.u, p))
        });
        let ctor = ctor.ok_or("java.lang.InternalError without a constructor of a String")?;
        let tpe = type_ref(self.u, class);
        let name = TName { name: self.names.intern("InternalError"), is_type: true };
        let tpt = self.bare(T::Ident { name }, Some(tpe), Some(class));
        let new = self.bare(T::New { tpt }, Some(tpe), None);
        let unit = self.class_symbol(crate::defn::UNIT)?;
        let throw = crate::special::throw_method(self.u);
        let throw_tpe = self.u.intern_type(Type::Sym(None, throw));
        let nothing = type_ref(self.u, self.u.defn().nothing);
        let mut b = Build::new(self.tpd, self.u, self.names, unit);
        let init = b.select(new, ctor, Span::NONE);
        let message = format!("{UNSUPPORTED_PREFIX}{reason}");
        let message = b.literal(Constant::String(message.encode_utf16().collect()), Span::NONE);
        let error = b.apply(init, &[message], tpe, Span::NONE);
        let fun = b.ident(throw, throw_tpe, Span::NONE);
        Ok(b.apply(fun, &[error], nothing, Span::NONE))
    }
}
