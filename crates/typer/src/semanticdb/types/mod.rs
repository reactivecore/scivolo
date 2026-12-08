// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/TypeOps.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/Type.scala

//! The SemanticDB `Type` of a type (dotty's `toSemanticType`).

mod constants;
mod refs;
mod scoped;

use super::SymbolNames;
use super::proto::Message;
use super::scopes::{LinkMode, Scopes};
use constants::{constant, string_constant};
use tasty::tags::CLASSconst;
use tasty::{SymbolId, Type, TypeId, Universe};

/// The field numbers of the cases of a `Type` and of their fields.
mod field {
    pub const TYPE_REF: u32 = 2;
    pub const STRUCTURAL: u32 = 7;
    pub const EXISTENTIAL: u32 = 9;
    pub const LAMBDA: u32 = 26;
    /// The parents of a `StructuralType`.
    pub const STRUCTURAL_TYPE: u32 = 4;
    /// The members of a `StructuralType`.
    pub const STRUCTURAL_DECLS: u32 = 5;
    /// The wildcards of an `ExistentialType`.
    pub const EXISTENTIAL_DECLS: u32 = 3;
    pub const ANNOTATED: u32 = 8;
    pub const BY_NAME: u32 = 13;
    pub const REPEATED: u32 = 14;
    pub const INTERSECTION: u32 = 17;
    pub const UNION: u32 = 18;
    pub const SINGLE: u32 = 20;
    pub const THIS: u32 = 21;
    pub const SUPER: u32 = 22;
    pub const CONSTANT: u32 = 23;
    pub const MATCH: u32 = 25;
    /// The prefix of a `TypeRef`, `SingleType` or `SuperType`, the type of an `AnnotatedType`,
    /// `ByNameType` or `RepeatedType`, the types of an intersection or union, the constant of a
    /// `ConstantType`, the scrutinee of a `MatchType` and the key of its case.
    pub const FIRST: u32 = 1;
    /// The symbol of a `TypeRef`, `SingleType` or `SuperType`, the cases of a `MatchType` and the
    /// body of a case.
    pub const SECOND: u32 = 2;
    /// The type arguments of a `TypeRef` and the annotations of an `AnnotatedType`.
    pub const THIRD: u32 = 3;
    /// The type of an `Annotation`.
    pub const ANNOTATION_TYPE: u32 = 1;
}

/// A type the translation does not support: one the typer leaves only in unfinished trees, a
/// wildcard argument without bounds, a reference to a parameter of a binder not seen.
#[derive(Debug)]
pub struct Unsupported;

/// The encoded `Type` message of a type, `None` for dotty's `Type.Empty`.
pub type Translated = Result<Option<Message>, Unsupported>;

/// The translation of types into SemanticDB types, naming the symbols they refer to.
pub struct SemanticTypes<'a> {
    pub u: &'a mut Universe,
    pub names: &'a mut SymbolNames,
    pub scopes: &'a mut Scopes,
    /// The symbol whose signature is translated, the owner of the fake symbols made.
    pub owner: SymbolId,
    /// How the scopes list their symbols.
    pub link: LinkMode,
}

impl<'a> SemanticTypes<'a> {
    /// Starts the translation of the types of `owner`'s signature, its scopes by symlinks.
    pub fn new(
        u: &'a mut Universe,
        names: &'a mut SymbolNames,
        scopes: &'a mut Scopes,
        owner: SymbolId,
    ) -> Self {
        SemanticTypes { u, names, scopes, owner, link: LinkMode::Symlinks }
    }
}

impl SemanticTypes<'_> {
    /// Translates `t`: references by symbol, with their prefix unless it is the `this` of the
    /// symbol's owner, `<FromJavaObject>` as `Any`; `this`, `super`, constant, annotated, by-name, repeated, applied,
    /// intersection, union and match types by their parts. Refuses the types `Unsupported`
    /// names (dotty's `toSemanticType`).
    pub fn translate(&mut self, t: TypeId) -> Translated {
        if let Some(elem) = self.u.repeated_elem(t) {
            return self.wrap(field::REPEATED, elem);
        }
        match *self.u.ty(t) {
            Type::Sym(_, sym) if sym == self.u.defn().from_java_object => {
                self.reference(None, self.u.defn().any)
            }
            Type::Sym(prefix, sym) => self.reference(prefix, sym),
            Type::TypeRef(..) | Type::TermRef(..) => self.unresolved(t),
            Type::Package(p) => self.reference(None, p),
            Type::This(class) => Ok(Some(self.this_type(class))),
            Type::Super(this, parent) => self.super_type(this, parent),
            Type::Constant(CLASSconst, bits) => self.translate(TypeId(bits as u32)),
            Type::Constant(tag, bits) => {
                Ok(constant(tag, bits).map(|c| one(field::CONSTANT, field::FIRST, &c)))
            }
            Type::Str(name) => {
                let c = string_constant(self.u.name(name));
                Ok(Some(one(field::CONSTANT, field::FIRST, &c)))
            }
            Type::Annotated(..) => self.annotated(t),
            Type::ByName(result) => self.wrap(field::BY_NAME, result),
            Type::Applied(tycon, args) => self.applied(tycon, self.u.types_of(args).to_vec()),
            Type::And(..) => self.flattened(t, field::INTERSECTION, |ty| matches!(ty, Type::And(..))),
            Type::Or(..) => self.flattened(t, field::UNION, |ty| matches!(ty, Type::Or(..))),
            Type::Match { scrutinee, cases, .. } => {
                self.match_type(scrutinee, self.u.types_of(cases).to_vec())
            }
            Type::Lambda { .. } => self.lambda(t),
            Type::Param(binder, index) => self.param(binder, index),
            Type::Refined(..) => self.structural(t),
            Type::Rec(_, parent) => self.translate(parent),
            Type::NoPrefix
            | Type::Skolem(..)
            | Type::Wildcard(_)
            | Type::Error
            | Type::Other(_)
            | Type::RecThis(_)
            | Type::Method { .. }
            | Type::Poly { .. } => Ok(None),
            _ => Err(Unsupported),
        }
    }

    /// Translates the types of the list `types`, `Type.Empty` as an empty message.
    pub fn all(&mut self, types: &[TypeId]) -> Result<Vec<Message>, Unsupported> {
        types.iter().map(|&t| Ok(self.translate(t)?.unwrap_or_default())).collect()
    }

    /// Translates `inner` into the case `case` whose first field holds it.
    fn wrap(&mut self, case: u32, inner: TypeId) -> Translated {
        let inner = self.translate(inner)?;
        let mut body = Message::default();
        body.optional(field::FIRST, inner.as_ref());
        Ok(Some(case_of(case, &body)))
    }

    /// Translates the annotated type `t`: the type under its annotations, then each annotation,
    /// the innermost first, by the type of its class's `this`.
    fn annotated(&mut self, mut t: TypeId) -> Translated {
        let mut classes = Vec::new();
        while let Type::Annotated(inner, annot) = *self.u.ty(t) {
            let Some(class) = self.u.class_symbol(annot) else { return Err(Unsupported) };
            classes.push(class);
            t = inner;
        }
        let mut body = Message::default();
        let inner = self.translate(t)?;
        body.optional(field::FIRST, inner.as_ref());
        for class in classes.into_iter().rev() {
            let annotation = self.annotation(class)?;
            body.message(field::THIRD, &annotation);
        }
        Ok(Some(case_of(field::ANNOTATED, &body)))
    }

    /// Encodes an annotation of class `class` as an `Annotation` message of the type of the
    /// class's `this`.
    pub fn annotation(&mut self, class: SymbolId) -> Result<Message, Unsupported> {
        let this = self.u.this_type(class);
        self.annotation_of_type(this)
    }

    /// Encodes an annotation whose tree has type `t` as an `Annotation` message.
    pub fn annotation_of_type(&mut self, t: TypeId) -> Result<Message, Unsupported> {
        let tpe = self.translate(t)?;
        let mut out = Message::default();
        out.optional(field::ANNOTATION_TYPE, tpe.as_ref());
        Ok(out)
    }

    /// Translates the intersection or union `t` into case `case` of its operands, flattened
    /// through the nodes `nested` tells.
    fn flattened(&mut self, t: TypeId, case: u32, nested: fn(&Type) -> bool) -> Translated {
        let mut operands = Vec::new();
        let mut todo = vec![t];
        while let Some(t) = todo.pop() {
            match *self.u.ty(t) {
                Type::And(a, b) | Type::Or(a, b, _) if nested(self.u.ty(t)) => todo.extend([b, a]),
                _ => operands.push(t),
            }
        }
        let mut body = Message::default();
        self.all(&operands)?.iter().for_each(|o| body.message(field::FIRST, o));
        Ok(Some(case_of(case, &body)))
    }

    /// Translates the match type of `scrutinee` with `cases`: the cases first, each its pattern
    /// and body, of a case with type variables those of the lambda's result.
    fn match_type(&mut self, scrutinee: TypeId, cases: Vec<TypeId>) -> Translated {
        let mut scases = Vec::new();
        for mut case in cases {
            if let Type::Lambda { binder, result, .. } = *self.u.ty(case) {
                self.scopes.bind(binder, case);
                case = result;
            }
            let Type::MatchCase(key, body) = *self.u.ty(case) else { return Err(Unsupported) };
            let mut scase = Message::default();
            let key = self.translate(key)?;
            let body = self.translate(body)?;
            scase.optional(field::FIRST, key.as_ref());
            scase.optional(field::SECOND, body.as_ref());
            scases.push(scase);
        }
        let mut body = Message::default();
        let scrutinee = self.translate(scrutinee)?;
        body.optional(field::FIRST, scrutinee.as_ref());
        scases.iter().for_each(|c| body.message(field::SECOND, c));
        Ok(Some(case_of(field::MATCH, &body)))
    }
}

/// Encodes a `Type` message of case `case` with fields `body`.
fn case_of(case: u32, body: &Message) -> Message {
    let mut out = Message::default();
    out.message(case, body);
    out
}

/// Encodes a `Type` message of case `case` whose one field `number` holds `inner`.
fn one(case: u32, number: u32, inner: &Message) -> Message {
    let mut body = Message::default();
    body.message(number, inner);
    case_of(case, &body)
}
