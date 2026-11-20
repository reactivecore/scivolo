// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Hashers.scala

mod basic;
mod tree;

use sha1::{Digest, Sha1};

use crate::Error;
use crate::class_def::{
    ClassDef, JsConstructorDef, JsMethodDef, JsMethodPropDef, JsPropertyDef, MethodDef, TopLevelExportDef,
    TopLevelExportKind,
};
use crate::data::DataOut;
use crate::version::Version;

/// Sets the version of a method to the SHA-1 hash of its definition, as Scala.js 1.22's
/// `Hashers.hashMethodDef` computes it; a method that has a hash keeps it.
pub fn hash_method_def(m: &mut MethodDef) -> Result<(), Error> {
    if m.version.is_hash() {
        return Ok(());
    }
    let mut h = TreeHasher::default();
    h.pos(&m.pos)?;
    h.out.i32(m.flags.0);
    h.method_ident(&m.name)?;
    h.original_name(&m.original_name);
    h.param_defs(&m.args)?;
    h.tpe(&m.result_type);
    if let Some(body) = &m.body {
        h.tree(body)?;
    }
    h.out.i32(m.optimizer_hints.0);
    m.version = h.finish();
    Ok(())
}

/// Sets the version of a JS constructor to its hash (`Hashers.hashJSConstructorDef`).
pub fn hash_js_constructor_def(c: &mut JsConstructorDef) -> Result<(), Error> {
    if c.version.is_hash() {
        return Ok(());
    }
    let mut h = TreeHasher::default();
    h.pos(&c.pos)?;
    h.out.i32(c.flags.0);
    h.param_defs(&c.args)?;
    h.opt_param_def(&c.rest_param)?;
    h.pos(&c.body.pos)?;
    h.trees(&c.body.before_super)?;
    h.tree(&c.body.super_call)?;
    h.trees(&c.body.after_super)?;
    h.out.i32(c.optimizer_hints.0);
    c.version = h.finish();
    Ok(())
}

/// Sets the version of a JS method to its hash (`Hashers.hashJSMethodDef`).
pub fn hash_js_method_def(m: &mut JsMethodDef) -> Result<(), Error> {
    if m.version.is_hash() {
        return Ok(());
    }
    let mut h = TreeHasher::default();
    h.pos(&m.pos)?;
    h.out.i32(m.flags.0);
    h.tree(&m.name)?;
    h.param_defs(&m.args)?;
    h.opt_param_def(&m.rest_param)?;
    h.tree(&m.body)?;
    h.out.i32(m.optimizer_hints.0);
    m.version = h.finish();
    Ok(())
}

/// Sets the version of a JS property to its hash (`Hashers.hashJSPropertyDef`).
pub fn hash_js_property_def(p: &mut JsPropertyDef) -> Result<(), Error> {
    if p.version.is_hash() {
        return Ok(());
    }
    let mut h = TreeHasher::default();
    h.pos(&p.pos)?;
    h.out.i32(p.flags.0);
    h.tree(&p.name)?;
    if let Some(getter) = &p.getter_body {
        h.tree(getter)?;
    }
    if let Some((param, body)) = &p.setter_arg_and_body {
        h.param_def(param)?;
        h.tree(body)?;
    }
    p.version = h.finish();
    Ok(())
}

/// Hashes the method of an exported method; other exports have no version
/// (`Hashers.hashTopLevelExportDef`).
pub fn hash_top_level_export_def(e: &mut TopLevelExportDef) -> Result<(), Error> {
    match &mut e.kind {
        TopLevelExportKind::Method(m) => hash_js_method_def(m),
        _ => Ok(()),
    }
}

/// Hashes every method, JS constructor, JS method and property and exported method of a
/// class that has no hash yet (`Hashers.hashClassDef`).
pub fn hash_class_def(c: &mut ClassDef) -> Result<(), Error> {
    c.methods.iter_mut().try_for_each(hash_method_def)?;
    c.js_constructor.iter_mut().try_for_each(hash_js_constructor_def)?;
    for member in &mut c.js_method_props {
        match member {
            JsMethodPropDef::Method(m) => hash_js_method_def(m)?,
            JsMethodPropDef::Property(p) => hash_js_property_def(p)?,
        }
    }
    c.top_level_export_defs.iter_mut().try_for_each(hash_top_level_export_def)
}

/// Collects the bytes `Hashers.TreeHasher` feeds its digest, and digests them.
#[derive(Default)]
struct TreeHasher {
    out: DataOut,
}

impl TreeHasher {
    fn finish(self) -> Version {
        Version::Hash(Sha1::digest(&self.out.bytes).into())
    }
}
