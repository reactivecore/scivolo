// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Serializers.scala

mod basic;
mod members;
mod tree;
mod ty;

use std::borrow::Borrow;
use std::hash::Hash;
use std::sync::Arc;

use rustc_hash::FxHashMap;

use crate::class_def::ClassDef;
use crate::data::DataOut;
use crate::names::MethodName;
use crate::position::Position;
use crate::ty::{BaseTypeRef, TypeRef};
use crate::utf16::Utf16String;
use crate::{Error, IR_MAGIC, IR_VERSION};

/// Serializes a class definition into the bytes of its `.sjsir` file, as Scala.js 1.22's
/// `Serializers.serialize` writes them.
///
/// Refuses (as Scala.js does) a typed closure with a rest parameter, a JS closure whose
/// result type is not `any`, and strings longer than 65535 bytes in modified UTF-8.
pub fn serialize(class_def: &ClassDef) -> Result<Vec<u8>, Error> {
    let mut serializer = Serializer::default();
    serializer.class_def(class_def)?;
    serializer.finish(class_def)
}

/// Assigns indices to entries in first-use order.
struct Table<K> {
    items: Vec<K>,
    index: FxHashMap<K, usize>,
}

impl<K> Default for Table<K> {
    fn default() -> Self {
        Table { items: Vec::new(), index: FxHashMap::default() }
    }
}

impl<K: Hash + Eq + Clone> Table<K> {
    fn index_of<Q: Hash + Eq + ?Sized>(&mut self, key: &Q, make: impl FnOnce() -> K) -> usize
    where
        K: Borrow<Q>,
    {
        if let Some(&i) = self.index.get(key) {
            return i;
        }
        let key = make();
        let i = self.items.len();
        self.items.push(key.clone());
        self.index.insert(key, i);
        i
    }
}

/// Writes a class definition: its body into `out` while it collects the tables, which
/// [`Serializer::finish`] writes before the body.
#[derive(Default)]
struct Serializer {
    out: DataOut,
    files: Table<Arc<str>>,
    names: Table<Arc<str>>,
    method_names: Table<MethodName>,
    strings: Table<Utf16String>,
    last_pos: Option<Position>,
}

impl Serializer {
    fn name_index(&mut self, name: &str) -> usize {
        self.names.index_of(name, || name.into())
    }

    fn method_name_index(&mut self, name: &MethodName) -> usize {
        if let Some(&i) = self.method_names.index.get(name) {
            return i;
        }
        self.name_index(name.simple_name.as_str());
        for type_ref in name.param_type_refs.iter().chain([&name.result_type_ref]) {
            let class = match type_ref {
                TypeRef::Class(c) => Some(c),
                TypeRef::Array(a) => match &a.base {
                    BaseTypeRef::Class(c) => Some(c),
                    BaseTypeRef::Prim(_) => None,
                },
                TypeRef::Prim(_) => None,
            };
            if let Some(c) = class {
                self.name_index(c.as_str());
            }
        }
        self.method_names.index_of(name, || name.clone())
    }

    fn finish(mut self, class_def: &ClassDef) -> Result<Vec<u8>, Error> {
        let mut head = DataOut::default();
        head.i32(IR_MAGIC);
        head.utf(IR_VERSION.encode_utf16())?;

        let class_name = class_def.name.name.as_str();
        head.count(class_name.len());
        head.raw(class_name.as_bytes());
        head.bool(class_def.has_entry_point());

        head.count(self.files.items.len());
        for file in &self.files.items {
            head.utf(file.encode_utf16())?;
        }

        head.count(self.names.items.len());
        for name in &self.names.items {
            head.count(name.len());
            head.raw(name.as_bytes());
        }

        head.count(self.method_names.items.len());
        for name in std::mem::take(&mut self.method_names.items) {
            let simple = self.names.index[name.simple_name.as_str()];
            head.count(simple);
            head.count(name.param_type_refs.len());
            for type_ref in &name.param_type_refs {
                ty::put_type_ref(&mut head, &mut self.names, type_ref);
            }
            ty::put_type_ref(&mut head, &mut self.names, &name.result_type_ref);
            head.bool(name.is_reflective_proxy);
            // Scala.js writes the simple name's index once more, after the body.
            self.out.count(simple);
        }

        head.count(self.strings.items.len());
        for s in &self.strings.items {
            head.utf(s.units().iter().copied())?;
        }

        head.raw(&self.out.bytes);
        Ok(head.bytes)
    }
}
