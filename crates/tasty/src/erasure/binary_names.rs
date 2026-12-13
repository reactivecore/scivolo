// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala

use super::Erased;
use super::compactify::compactify;
use crate::symbols::{decode, defined_name, encode, jdk_nested_name, module_class_name, module_name};
use crate::tags::{OBJECT as MODULE, SYNTHETIC};
use crate::{Kind, SymbolId, Type, TypeId, Universe};

impl Universe {
    /// The binary name of class `c`: `pkg.Name`, `Outer$Inner`, `Object$Inner`; target names encoded,
    /// a JDK class Scala Native renames under its defined name when outer, unless the nested class
    /// is a class file's (`Enum$EnumDesc`), a nested one it renames (`VarHandle$AccessMode`) under
    /// its JDK name; a nested name `compactify`d unless its owner is Java-defined.
    pub fn binary_name(&self, c: SymbolId) -> String {
        self.class_name_with(c, compactify)
    }

    /// Finds the class of binary name `name`: a class of a package, its name encoded (`$bar`), or
    /// one nested in classes and objects whose names have no `$`.
    pub fn class_of_binary_name(&mut self, name: &str) -> Option<SymbolId> {
        let (pkg, flat) = name.rsplit_once('.').unwrap_or(("", name));
        let package = self.package(pkg)?;
        let decoded = decode(flat);
        if decoded != flat {
            let decls = self.decl(package, &decoded).unwrap_or_default();
            if let Some(c) =
                decls.into_iter().find(|&d| self.symbol(d).kind == Kind::Class && self.binary_name(d) == name)
            {
                return Some(c);
            }
        }
        let mut owners = vec![package];
        for segment in flat.split('$').filter(|s| !s.is_empty()) {
            let mut inner = Vec::new();
            for o in owners {
                for n in [segment.to_owned(), module_class_name(segment)] {
                    let decls = self.decl(o, &n).unwrap_or_default();
                    inner.extend(decls.into_iter().filter(|&d| self.symbol(d).kind == Kind::Class));
                }
            }
            owners = inner;
        }
        owners.into_iter().find(|&c| self.binary_name(c) == name)
    }

    /// Tells whether type `t` erases to an object's class, which `null` does not conform to
    /// (dotty's `isNullableClass`), as `O.type | Null`, `O.type & AnyRef` and `T <: O.type` do.
    pub fn is_module_erasure(&mut self, t: TypeId) -> bool {
        let erased = self.erase(t);
        let Erased::Class(name) = &erased else { return false };
        if self.class_of_binary_name(name).is_some_and(|c| self.is_module_class(c)) {
            return true;
        }

        let mut parts = vec![t];
        while let Some(p) = parts.pop() {
            let p = self.dealias(p);
            let module_ref = self.sym_of(p).is_some_and(|s| self.is_module(s));
            let p = self.widen(p);
            if let Type::Or(a, b, _) | Type::And(a, b) = *self.ty(p) {
                parts.extend([a, b]);
            } else if (module_ref || self.class_symbol(p).is_some_and(|c| self.is_module_class(c)))
                && self.erase(p) == erased
            {
                return true;
            }
        }
        false
    }

    /// `binary_name` without `compactify`, the prefix of an expanded name (`C$$$outer`).
    pub fn expanded_binary_name(&self, c: SymbolId) -> String {
        self.class_name_with(c, str::to_owned)
    }

    fn class_name_with(&self, c: SymbolId, compactify: fn(&str) -> String) -> String {
        let s = self.symbol(c);
        let name = encode(self.class_target(c).as_deref().unwrap_or(&s.name));
        match s.owner {
            Some(o) if self.symbol(o).kind == Kind::Class => {
                let mut outer = self.class_name_with(o, compactify);
                let module = module_name(&outer);
                let jdk = self.is_from_jdk_jars(o) || self.is_from_classfile(c);
                match defined_name(module.unwrap_or(&outer)).filter(|_| !jdk) {
                    Some(d) if module.is_some() => outer = module_class_name(d),
                    Some(d) => outer = d.to_owned(),
                    None => {}
                }
                let flat_start = outer.rfind('.').map_or(0, |i| i + 1);
                let module = s.flags.has(MODULE).then(|| module_name(&name)).flatten();
                let simple = module.unwrap_or(&name);
                let mut flat = String::with_capacity(outer.len() - flat_start + 1 + simple.len());
                flat.push_str(&outer[flat_start..]);
                if !flat.ends_with('$') {
                    flat.push('$');
                }
                flat.push_str(simple);
                outer.truncate(if flat_start > 1 { flat_start } else { 0 });
                outer.push_str(&if self.is_java_defined(o) { flat } else { compactify(&flat) });
                if let Some(jdk) = jdk_nested_name(&outer) {
                    outer = jdk.to_owned();
                }
                if module.is_some() {
                    outer.push('$');
                }
                outer
            }
            Some(o) if o != self.root() => {
                let mut full = String::with_capacity(self.full_name_len(o) + 1 + name.len());
                self.push_full_name(o, &mut full);
                full.push('.');
                full.push_str(&name);
                full
            }
            _ => name,
        }
    }

    /// The `@targetName` of class `c`; a module class's is its object's, or its companion class's
    /// when synthetic, followed by `$` (dotty's `targetName`).
    pub fn class_target(&self, c: SymbolId) -> Option<String> {
        let s = self.symbol(c);
        if !s.flags.has(MODULE) {
            return s.target.clone();
        }
        let owner = s.owner.filter(|&o| self.may_declare_targets(o))?;
        let name = module_name(&s.name)?;
        let synthetic = s.flags.has(SYNTHETIC);
        let decls = &self.symbol(owner).decls;
        let carrier = decls.iter().map(|&d| self.symbol(d)).find(|d| {
            d.name == name && d.kind == if synthetic { Kind::Class } else { Kind::Val } && d.target.is_some()
        });
        carrier.and_then(|d| d.target.as_deref()).map(module_class_name)
    }
}
