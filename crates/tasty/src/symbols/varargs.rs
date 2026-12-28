//! The Java varargs of JDK methods, which javalib declares with a plain array parameter: their
//! last parameter typed `Array[T] @Repeated`, as dotty reads Java varargs.

use super::{Kind, SymbolId, Universe};
use crate::types::{Type, TypeId};

/// JDK methods with varargs that javalib has: class, method, number of parameters.
const VARARGS: [(&str, &str, usize); 45] = [
    ("java.io.PrintStream", "format", 2),
    ("java.io.PrintStream", "printf", 2),
    ("java.io.PrintWriter", "format", 2),
    ("java.io.PrintWriter", "printf", 2),
    ("java.lang.ProcessBuilder", "<init>", 1),
    ("java.lang.ProcessBuilder", "command", 1),
    ("java.lang.String", "format", 2),
    ("java.lang.String", "format", 3),
    ("java.lang.String", "formatted", 1),
    ("java.lang.String", "join", 2),
    ("java.lang.System$.Logger", "log", 3),
    ("java.lang.System$.Logger", "log", 4),
    ("java.nio.channels.FileChannel", "open", 2),
    ("java.nio.channels.FileChannel", "open", 3),
    ("java.nio.file.Path", "of", 2),
    ("java.nio.file.Paths", "get", 2),
    ("java.nio.file.Watchable", "register", 2),
    ("java.nio.file.Watchable", "register", 3),
    ("java.nio.file.spi.FileSystemProvider", "checkAccess", 2),
    ("java.nio.file.spi.FileSystemProvider", "copy", 3),
    ("java.nio.file.spi.FileSystemProvider", "createDirectory", 2),
    ("java.nio.file.spi.FileSystemProvider", "createSymbolicLink", 3),
    ("java.nio.file.spi.FileSystemProvider", "getFileAttributeView", 3),
    ("java.nio.file.spi.FileSystemProvider", "move", 3),
    ("java.nio.file.spi.FileSystemProvider", "newAsynchronousFileChannel", 4),
    ("java.nio.file.spi.FileSystemProvider", "newByteChannel", 3),
    ("java.nio.file.spi.FileSystemProvider", "newFileChannel", 3),
    ("java.nio.file.spi.FileSystemProvider", "newInputStream", 2),
    ("java.nio.file.spi.FileSystemProvider", "newOutputStream", 2),
    ("java.nio.file.spi.FileSystemProvider", "readAttributes", 3),
    ("java.nio.file.spi.FileSystemProvider", "setAttribute", 4),
    ("java.util.Arrays", "asList", 1),
    ("java.util.Collections", "addAll", 2),
    ("java.util.EnumSet", "of", 2),
    ("java.util.List", "of", 1),
    ("java.util.Map", "ofEntries", 1),
    ("java.util.Objects", "hash", 1),
    ("java.util.Set", "of", 1),
    ("java.util.concurrent.CompletableFuture", "allOf", 1),
    ("java.util.concurrent.CompletableFuture", "anyOf", 1),
    ("java.util.concurrent.ForkJoinTask", "invokeAll", 1),
    ("java.util.stream.DoubleStream", "of", 1),
    ("java.util.stream.IntStream", "of", 1),
    ("java.util.stream.LongStream", "of", 1),
    ("java.util.stream.Stream", "of", 1),
];

impl Universe {
    /// Method type `t` of `def`, its last array parameter marked repeated if the JDK declares it
    /// as varargs and the class may be the JDK's.
    pub fn with_java_varargs(&mut self, def: SymbolId, t: TypeId) -> TypeId {
        let s = self.symbol(def);
        let Some(owner) = s.owner.filter(|_| s.kind == Kind::Def) else { return t };
        if !self.may_be_java(owner) {
            return t;
        }
        let (name, class) = (s.name.clone(), self.full_name(owner));
        let class = super::module_name(&class).unwrap_or(&class);
        let counts: Vec<usize> =
            VARARGS.iter().filter(|&&(c, m, _)| c == class && m == name).map(|&(_, _, n)| n).collect();
        if counts.is_empty() {
            return t;
        }
        self.mark_last_array(t, &counts)
    }

    /// `t` with the last parameter of its first clause marked repeated if that clause has one of
    /// `counts` parameters, the last an array.
    fn mark_last_array(&mut self, t: TypeId, counts: &[usize]) -> TypeId {
        match *self.types.get(t) {
            Type::Poly { binder, params, result } => {
                let result = self.mark_last_array(result, counts);
                self.types.intern(Type::Poly { binder, params, result })
            }
            Type::Method { binder, params, result, implicit, contextual }
                if counts.contains(&self.types.params_of(params).len()) =>
            {
                let mut params = self.types.params_of(params).to_vec();
                let last = params.last_mut().expect("a parameter");
                if self.is_array(last.1) {
                    let repeated = self.class_ref("scala.annotation.internal.Repeated");
                    last.1 = self.types.intern(Type::Annotated(last.1, repeated));
                }
                self.types.intern_method(binder, &params, result, implicit, contextual)
            }
            _ => t,
        }
    }

    /// Whether `t` is `Array[e]`.
    pub fn is_array(&mut self, t: TypeId) -> bool {
        match *self.types.get(t) {
            Type::Applied(c, args) => {
                self.types.types_of(args).len() == 1 && self.is_class_named(c, super::defn::ARRAY)
            }
            _ => false,
        }
    }
}
