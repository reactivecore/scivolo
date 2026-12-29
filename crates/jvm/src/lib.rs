//! A JVM backend: class files from the lowered trees (ADR 0101).

mod codegen;
pub mod files;
pub mod jar;
pub mod javac;
pub mod macro_vm;
pub mod processes;
pub mod report;
pub mod suspended;

pub use codegen::{
    ApiKind, ClassApi, ClassBytes, DefApi, MAIN_DESCRIPTOR, NonLocal, forwarded_methods, non_local,
    scala_name, sealed_java_enums, tasty_only, unit, unit_for_zinc,
};
