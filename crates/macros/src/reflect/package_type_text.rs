// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/printers/Extractors.scala
//   compiler/src/scala/quoted/runtime/impl/printers/SourceCode.scala
//! The package types as the printers of `quotes.reflect` and `toString` show them.

use super::package_types::{Form, PackageType};
use crate::host::Host;
use tasty::Highlight;
use typer::tpd::TNodeId;

impl Host {
    /// Shows `t` as `Printer.TypeReprStructure` does if `structure`, else as `toString`.
    pub fn package_text(&self, t: PackageType, structure: bool) -> String {
        let prefix = match self.package_prefix(t) {
            Some(p) => self.package_text(p, structure),
            None if structure => "NoPrefix()".to_owned(),
            None => "NoPrefix".to_owned(),
        };
        let name = self.name(t.package);
        let what = match t.form {
            Form::This => return format!("ThisType({prefix})"),
            Form::ClassRef | Form::BareClassRef | Form::ValueTypeRef => "TypeRef",
            _ => "TermRef",
        };
        match t.form {
            _ if structure => format!("{what}({prefix}, \"{name}\")"),
            Form::ClassRef | Form::BareClassRef | Form::ClassTermRef => {
                format!("{what}({prefix},module class {name})")
            }
            _ => format!("{what}({prefix},object {name})"),
        }
    }

    /// Shows `t` as `Printer.TypeReprCode` does, highlighted if `ansi`.
    pub fn shown_package(&self, t: PackageType, ansi: bool) -> String {
        let of = |package, form| self.shown_package(PackageType { package, form }, ansi) + ".";
        let mut out = match (t.form, self.package_owner(t.package)) {
            (Form::BareRef, _) | (_, None) => String::new(),
            (Form::Ref, Some(owner)) => of(owner, Form::BareRef),
            (_, Some(owner)) if owner == self.u.root() => String::new(),
            (Form::This | Form::BareClassRef, Some(owner)) => self.u.full_name(owner) + ".",
            (_, Some(owner)) => of(owner, Form::This),
        };
        Highlight::Type.write(&mut out, &self.name(t.package), ansi);
        out
    }

    /// Shows tree `t` as `Printer.TreeCode` does if `Ref` of a package value made it, by its name
    /// only unless `full`; none for another tree.
    pub fn shown_package_ref(&self, t: TNodeId, full: bool, ansi: bool) -> Option<String> {
        let package = self.tpd.sym(t).filter(|_| self.package_refs.contains(&t))?;
        let form = if full { Form::Ref } else { Form::BareRef };
        Some(self.shown_package(PackageType { package, form }, ansi))
    }
}
