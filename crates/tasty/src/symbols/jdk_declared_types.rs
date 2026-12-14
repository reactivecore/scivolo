//! The types of members the JDK's declarations (`libs/jdk-stubs/`) and a JDK jar's TASTy declare.

use super::jdk_declarations::JDK_DECLARATIONS;
use super::{FileId, Kind, SymbolId, Universe};
use crate::tags::{BYTEconst, FINAL, SHORTconst};
use crate::types::{Type, TypeId};

impl Universe {
    /// Type `t` of a member of file `file` with its repeated parameters `Seq[T] @Repeated` made
    /// Java varargs, `Array[T] @Repeated`, if the file holds JDK declarations or is a JDK jar's.
    pub fn with_declared_varargs(&mut self, file: FileId, t: TypeId) -> TypeId {
        let path = &self.loaded(file).path;
        let jdk_jar = self.library.jar_of(path).is_some_and(|j| self.class_path.jdk_jars.contains(&j));
        if !path.starts_with(JDK_DECLARATIONS) && !jdk_jar {
            return t;
        }
        self.map_type(t, &mut |u, part| {
            let (seq, annot) = u.annotated(part)?;
            let args = u.applied(seq)?.1.to_vec();
            let repeated = u.is_class_named(annot, super::defn::REPEATED_ANNOT);
            if !repeated || args.len() != 1 {
                return None;
            }
            let array = u.class_ref("scala.Array");
            let array = u.intern_applied(array, &args);
            Some(u.intern_type(Type::Annotated(array, annot)))
        })
    }

    /// Type `t` of value `sym` of file `file` made the constant of its `Byte` or `Short` literal
    /// right-hand side if the file holds JDK declarations and `sym` is final, as Java's
    /// `static final` fields with a constant are.
    pub fn with_declared_constant(&mut self, sym: SymbolId, file: FileId, t: TypeId) -> TypeId {
        let s = self.symbol(sym);
        let declared = self.loaded(file).path.starts_with(JDK_DECLARATIONS);
        if !declared || s.kind != Kind::Val || !s.flags.has(FINAL) {
            return t;
        }
        let Some((file, rhs)) = self.body(sym) else { return t };
        let n = self.file(file).0.node(rhs);
        match n.tag {
            BYTEconst | SHORTconst => self.intern_type(Type::Constant(n.tag, n.a)),
            _ => t,
        }
    }
}
