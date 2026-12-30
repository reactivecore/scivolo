// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/core/SymUtils.scala
//   compiler/src/dotty/tools/dotc/report.scala
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! The feature warnings on implicit conversions and ad hoc extensions not enabled by
//! `scala.language`.

use super::Typer;
use super::experimental::deprecation::located;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::Span;
use syntax::config::{Features, SourceVersion};
use syntax::diag::Category;
use tasty::tags::{ABSTRACT, GIVEN, IMPLICIT, INTO, OPEN, PRIVATE, SEALED, SYNTHETIC, TRAIT};
use tasty::{Kind, SymbolId, Type, TypeId};

/// The class of given conversions.
const CONVERSION: &str = "scala.Conversion";
/// The feature `implicitConversions`, by flag and name.
const IMPLICIT_CONVERSIONS: (Features, &str) = (Features::IMPLICIT_CONVERSIONS, nme::IMPLICIT_CONVERSIONS);
/// How deep `is_conversion_target` looks into a type.
const MAX_INTO_DEPTH: u32 = 32;

impl Typer<'_> {
    /// Warns at `span` of the definition of `sym` if it is an old-style implicit conversion, an
    /// `implicit def` with one explicit parameter but that of an implicit class, where implicit
    /// conversions are not enabled in `ctx` (dotty's `checkImplicitConversionDefOK`).
    pub fn check_implicit_conversion_def(&mut self, sym: SymbolId, span: Span, ctx: Ctx) {
        if !self.u.symbol(sym).flags.has(IMPLICIT) || !self.is_old_style_conversion(sym) {
            return;
        }
        let site = self.top_level_class(sym);
        let description = format!("Definition of implicit conversion {}", self.syms.described(self.u, sym));
        self.check_feature(IMPLICIT_CONVERSIONS, description, site, span, ctx);
    }

    /// Warns at `converted`, a tree converted by implicit value `conversion` to `pt` if given, if it
    /// calls the `apply` of a `scala.Conversion` and implicit conversions are not enabled in
    /// `ctx`; not if `pt` is an `into` type (dotty's `checkImplicitConversionUseOK`).
    pub fn check_implicit_conversion_use(
        &mut self,
        conversion: SymbolId,
        converted: TNodeId,
        pt: Option<TypeId>,
        ctx: Ctx,
    ) {
        if pt.is_some_and(|pt| self.is_conversion_target(pt, MAX_INTO_DEPTH)) {
            return;
        }
        let apply =
            self.tpd.sym(self.tpd.meth_part(converted)).filter(|&a| self.u.symbol(a).name == nme::APPLY);
        let owner = apply.and_then(|a| self.u.symbol(a).owner);
        let class = self.u.class_ref(CONVERSION);
        let applies = match (owner, self.u.class_symbol(class)) {
            (Some(o), Some(c)) => self.u.derives_from(o, c),
            _ => false,
        };
        if !applies {
            return;
        }
        let description = format!("Use of implicit conversion {}", located(self, conversion));
        self.check_feature(IMPLICIT_CONVERSIONS, description, None, self.tpd.span(converted), ctx);
    }

    /// Whether `pt` is a class or opaque type declared `into`, an `into[T]` or `T @$into`, or an
    /// application of, refinement of, or intersection or union of such types (dotty's
    /// `isConversionTargetType`, where `T @$into` is revealed as `into[T]`).
    fn is_conversion_target(&mut self, pt: TypeId, depth: u32) -> bool {
        let pt = self.zonk(pt);
        let into = self.conversion_into();
        if let Some((_, annot)) = self.u.annotated(pt)
            && into.is_some_and(|(_, silent)| self.u.class_symbol(annot) == Some(silent))
        {
            return true;
        }
        let pt = self.u.dealias(pt);
        if depth == 0 {
            return false;
        }
        match *self.u.ty(pt) {
            Type::Applied(tycon, _) => {
                let s = self.u.sym_of(tycon).or_else(|| self.u.resolve_ref(tycon));
                into.is_some_and(|(into, _)| s == Some(into)) || self.is_conversion_target(tycon, depth - 1)
            }
            Type::And(a, b) | Type::Or(a, b, _) => {
                self.is_conversion_target(a, depth - 1) && self.is_conversion_target(b, depth - 1)
            }
            Type::Refined(parent, ..) => self.is_conversion_target(parent, depth - 1),
            Type::Sym(..) | Type::TypeRef(..) => {
                let s = self.u.sym_of(pt).or_else(|| self.u.resolve_ref(pt));
                s.is_some_and(|s| self.u.symbol(s).kind.is_type() && self.u.symbol(s).flags.has(INTO))
            }
            _ => false,
        }
    }

    /// Whether implicit method `sym` takes one parameter in a clause that is not implicit, first,
    /// and is not the conversion of an implicit class (dotty's
    /// `isOldStyleImplicitConversion(directOnly = true)`).
    fn is_old_style_conversion(&mut self, sym: SymbolId) -> bool {
        if self.u.symbol(sym).kind != Kind::Def {
            return false;
        }
        let info = self.u.info(sym);
        let clauses = self.u.param_clauses(info);
        if !matches!(clauses.first(), Some((false, params)) if params.len() == 1) {
            return false;
        }
        let result = self.u.result_type(info);
        let Some(class) = self.u.class_symbol(result) else { return true };
        let (s, c) = (self.u.symbol(sym), self.u.symbol(class));
        let co_defined = (s.flags.has(SYNTHETIC) || c.flags.has(IMPLICIT) || c.flags.has(GIVEN))
            && s.name == c.name
            && s.owner == c.owner;
        !co_defined
    }

    /// The class owning `sym` that a package owns.
    fn top_level_class(&self, sym: SymbolId) -> Option<SymbolId> {
        let mut s = sym;
        loop {
            let owner = self.u.symbol(s).owner?;
            if self.u.symbol(owner).kind == Kind::Package {
                return self.u.is_class(s).then_some(s);
            }
            s = owner;
        }
    }

    /// Warns at `span`, parent `c` of class `cls`, under `-source future` where `adhocExtensions` is
    /// not enabled in `ctx`, if `c` is defined in another file and is a class neither `open`,
    /// abstract, Java-defined nor of Scala 2 (or Java-defined and sealed), or private, as `class B
    /// extends A` for `class A` of another file (dotty's `checkedParentType` in `Namer`). A class
    /// named as a JDK one counts as Java-defined, also javalib's.
    pub fn check_adhoc_extension(&mut self, cls: SymbolId, c: SymbolId, span: Span, ctx: Ctx) {
        let flags = self.u.symbol(c).flags;
        let java = self.u.is_java_defined(c) || self.is_java_class_name(c);
        let open = [ABSTRACT, OPEN, TRAIT].into_iter().any(|f| flags.has(f)) || java || self.u.is_scala2(c);
        let sealed = flags.has(SEALED) && java || !open || flags.has(PRIVATE);
        let file = |t: &Self, s: SymbolId| t.syms.def_trees.get(&s).map(|&d| t.file_of(t.ast.span(d)));
        if !self.source_version.is_at_least(SourceVersion::FUTURE_VERSION)
            || !sealed
            || file(self, c) == file(self, cls)
        {
            return;
        }
        let shown = self.syms.described(self.u, c);
        let description = format!("Unless {shown} is declared 'open', its extension in a separate file");
        let site = self.top_level_class(cls);
        self.check_feature((Features::ADHOC_EXTENSIONS, nme::ADHOC_EXTENSIONS), description, site, span, ctx);
    }

    /// Warns at `span` that `description` should be enabled where `feature`, by flag and name, is
    /// not enabled in `ctx`, explaining the feature unless a warning for `site`, if any, did and
    /// was not retracted; once for a tree typed again (dotty's `checkFeature`, `report.featureWarning`).
    fn check_feature(
        &mut self,
        (flag, name): (Features, &str),
        description: String,
        site: Option<SymbolId>,
        span: Span,
        ctx: Ctx,
    ) {
        if !span.exists() || self.warned_of_feature(span) || self.feature_enabled(flag, name, ctx) {
            return;
        }
        let feature = format!("scala.language.{name}");
        let explained_at = site.and_then(|s| self.feature_sites.get(&s));
        let explained = explained_at.is_some_and(|&at| self.warned_of_feature(at));
        let explain = match explained {
            false => format!(
                "\nSee the Scala docs for value {feature} for a discussion\nwhy the feature should be explicitly enabled."
            ),
            true => String::new(),
        };
        let text = format!(
            "{description} should be enabled\nby adding the import clause 'import {feature}'\nor by setting \
             the compiler option -language:{name}.{explain}"
        );
        if let Some(site) = site.filter(|_| !explained) {
            self.feature_sites.insert(site, span);
        }
        self.diags.conditional_warning_at(
            Category::Feature,
            span.start(),
            span.end(),
            span.point(),
            text,
            None,
        );
    }

    /// Tells whether a feature warning is reported at `span`.
    fn warned_of_feature(&self, span: Span) -> bool {
        let at = (span.start(), span.end(), Some(span.point()));
        let feature = Some(Category::Feature);
        self.diags.items.iter().any(|d| d.category == feature && (d.start, d.end, d.offset) == at)
    }
}
