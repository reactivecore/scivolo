// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/classfile/ClassfileParser.scala
//! The children of sealed Java classes and Java enums, from their class files.

use super::super::{Kind, SymbolId, Universe};
use super::signatures::cooked;
use crate::tags::SEALED;
use classfile::ACC_ENUM;

/// The children a Java class's class file gives it: its permitted subclasses by internal name or
/// its enum constants, by field.
enum JavaChildren {
    Permitted(Vec<String>),
    Constants(Vec<SymbolId>),
    ConstantNames(Vec<String>),
}

impl Universe {
    /// Lists the children of class `c` that its Java class file gives it, as dotty's `children`
    /// lists the `Child` annotations `ClassfileParser` adds: the classes of its
    /// `PermittedSubclasses`, the last first, else the constants of a Java enum in the order of
    /// their fields. The class file is the one `c` was entered from, else the JDK's of a `java.*`
    /// class of the library. `None` if it is neither sealed nor an enum; the name of a child not
    /// found as the error.
    pub fn java_children(&mut self, c: SymbolId) -> Option<Result<Vec<SymbolId>, String>> {
        let children = self.java_children_of(c)?;
        let resolved = match children {
            JavaChildren::Permitted(names) => self.permitted_children(names),
            JavaChildren::Constants(fields) => Ok(fields),
            JavaChildren::ConstantNames(names) => {
                let statics = self.companion_module(c).and_then(|m| self.module_class(m));
                let Some(statics) = statics else { return Some(Err(self.full_name(c))) };
                names.iter().map(|n| self.java_constant(statics, n).ok_or_else(|| n.clone())).collect()
            }
        };
        Some(resolved)
    }

    /// The children class file of `c` gives it, as `java_children` describes.
    fn java_children_of(&mut self, c: SymbolId) -> Option<JavaChildren> {
        if !self.is_class(c) || self.is_module_class(c) {
            return None;
        }
        if self.is_from_classfile(c) {
            if !self.symbol(c).flags.has(SEALED) {
                return None;
            }
            if let Some(names) = self.loaders.classfile_permitted.get(&c).cloned() {
                return Some(JavaChildren::Permitted(names));
            }
            let statics = self.companion_module(c).and_then(|m| self.module_class(m))?;
            let decls = self.decls(statics).ok()?;
            let fields: Vec<SymbolId> =
                decls.into_iter().filter(|d| self.loaders.classfile_enum_fields.contains(d)).collect();
            return (!fields.is_empty()).then_some(JavaChildren::Constants(fields));
        }

        let info = self.jdk_class_of(c)?;
        if !info.permitted.is_empty() {
            return Some(JavaChildren::Permitted(info.permitted.clone()));
        }
        let constants = info.fields.iter().filter(|f| f.access & ACC_ENUM != 0);
        let names: Vec<String> = constants.map(|f| f.name.clone()).collect();
        let enum_class = info.access & ACC_ENUM != 0 && !names.is_empty();
        enum_class.then_some(JavaChildren::ConstantNames(names))
    }

    /// The classes of internal names `names`, a `PermittedSubclasses`, as dotty's `children` lists
    /// them: the last first, but classes of Java sources in the order of their definitions in
    /// their file, as dotty's `addChild` enters them. The error names a class not found, or the
    /// classes of Java sources in several files, whose order dotty takes from its compile order.
    fn permitted_children(&mut self, mut names: Vec<String>) -> Result<Vec<SymbolId>, String> {
        let sources = self.java_sources();
        let positions: Option<Vec<(usize, Vec<usize>)>> =
            names.iter().map(|n| sources.as_ref()?.position(n)).collect();
        match positions {
            Some(p) if p.iter().any(|(file, _)| *file != p[0].0) => return Err(names.join(", ")),
            Some(p) => {
                let mut keyed: Vec<_> = p.into_iter().zip(names).collect();
                keyed.sort();
                names = keyed.into_iter().map(|(_, n)| n).collect();
            }
            None => names.reverse(),
        }

        let class = |u: &mut Universe, n: &String| {
            let t = cooked(u, n);
            u.class_symbol(t).ok_or_else(|| n.clone())
        };
        names.iter().map(|n| class(self, n)).collect()
    }

    /// The value `name` of object class `statics`, entered from its JDK class file if the library
    /// lacks it.
    fn java_constant(&mut self, statics: SymbolId, name: &str) -> Option<SymbolId> {
        let value = |u: &mut Universe| {
            u.decls_named(statics, name).into_iter().find(|&d| u.symbol(d).kind == Kind::Val)
        };
        value(self).or_else(|| {
            self.enter_jdk_named(statics, name);
            value(self)
        })
    }
}
