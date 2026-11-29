//! A JVM backend: class files from the lowered trees (docs/research/46-jvm-backend.md).

mod codegen;
pub mod jar;
pub mod javac;
pub mod macro_vm;
pub mod report;

pub use codegen::{
    ApiKind, ClassApi, ClassBytes, DefApi, MAIN_DESCRIPTOR, NonLocal, forwarded_methods, unit, unit_for_zinc,
};
