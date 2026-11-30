//! A loaded top-level file: its bytes, and its trees and names decoded on first use.

use super::bodies::BodyInfo;
use crate::shared::Shared;
use crate::{Ast, NodeId, Tasty};
use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

/// A file's trees, and its name table shown as text.
pub struct Decoded {
    pub ast: Ast,
    pub names: Vec<String>,
    /// Whether each name is of a kind other than `Utf8`.
    pub derived: Vec<bool>,
    /// Whether the file is of the Scala 2 standard library (`SCALA2STANDARDLIBRARY`).
    pub scala2: bool,
}

impl Decoded {
    pub fn parse(bytes: &[u8]) -> crate::Result<Decoded> {
        let tasty = Tasty::parse(bytes)?;
        let Some(section) = tasty.section("ASTs") else {
            return Err(crate::Error { pos: 0, msg: "no ASTs section".into() });
        };
        let ast = Ast::parse(section.bytes)?;
        let attributes = tasty.attributes()?;
        Ok(Decoded {
            ast,
            names: tasty.names.iter().map(|(r, _)| tasty.names.show(r)).collect(),
            derived: tasty.names.iter().map(|(_, n)| !matches!(n, crate::Name::Utf8(_))).collect(),
            scala2: attributes.iter().any(|a| matches!(a, crate::Attribute::Flag(1))),
        })
    }
}

pub struct Loaded {
    /// Its path in the library.
    pub path: String,
    pub bytes: Cow<'static, [u8]>,
    pub scala2: bool,
    decoded: OnceLock<Decoded>,
    /// The trees its symbol table entered and their tags, checked when it is decoded.
    entered: Vec<(NodeId, u8)>,
    /// Its spans and signatures, decoded when a body is first read.
    body_info: OnceLock<crate::Result<BodyInfo>>,
}

impl Loaded {
    /// A file whose symbols were entered from a symbol table built from the same bytes.
    pub fn undecoded(
        path: &str,
        bytes: Cow<'static, [u8]>,
        scala2: bool,
        entered: Vec<(NodeId, u8)>,
    ) -> Self {
        let (decoded, body_info) = (OnceLock::new(), OnceLock::new());
        Self { path: path.to_owned(), bytes, scala2, decoded, entered, body_info }
    }

    /// Its spans and signatures, decoded on first use.
    pub fn body_info(&self) -> &crate::Result<BodyInfo> {
        self.body_info.get_or_init(|| BodyInfo::decode(&self.bytes))
    }

    pub fn decoded_now(path: &str, bytes: Cow<'static, [u8]>, decoded: Decoded) -> Self {
        let loaded = Self::undecoded(path, bytes, decoded.scala2, Vec::new());
        let _ = loaded.decoded.set(decoded);
        loaded
    }

    /// Its trees and names, decoded on first use.
    pub fn decoded(&self) -> &Decoded {
        self.decoded.get_or_init(|| {
            let path = &self.path;
            let d = Decoded::parse(&self.bytes).unwrap_or_else(|e| {
                panic!("{path}: no longer decodes as when its symbol table was built: {e}")
            });
            let ast = &d.ast;
            let wrong =
                self.entered.iter().find(|&&(id, tag)| id.0 as usize >= ast.len() || ast.tag(id) != tag);
            if let Some((id, tag)) = wrong {
                panic!("{path}: symbol table entry at tree {} (tag {tag}) does not match the file", id.0);
            }
            d
        })
    }

    pub fn is_decoded(&self) -> bool {
        self.decoded.get().is_some()
    }

    /// The source path its `SOURCEFILE` attribute records, else, as TASTy before 3.4 has no such
    /// attribute, the first its Positions section records.
    pub fn source_path(&self) -> Option<String> {
        let tasty = Tasty::parse(&self.bytes).ok()?;
        let attributes = tasty.attributes().ok().unwrap_or_default();
        let attribute = attributes.into_iter().find_map(|a| match a {
            crate::Attribute::SourceFile(n) => Some(n),
            crate::Attribute::Flag(_) => None,
        });
        let positions =
            || crate::positions::first_source(tasty.section("Positions")?.bytes).ok()?.map(crate::NameRef);
        match tasty.names.get(attribute.or_else(positions)?)? {
            crate::Name::Utf8(path) => Some((*path).to_owned()),
            _ => None,
        }
    }
}

/// Returns file `file` of the loaded files `files`.
#[inline]
pub fn get(files: &Shared<Vec<Arc<Loaded>>>, file: crate::FileId) -> &Loaded {
    files.get(file.0, |files, i| &*files[i as usize])
}

impl super::Universe {
    /// Returns loaded file `file`.
    #[inline]
    pub fn loaded(&self, file: crate::FileId) -> &Loaded {
        get(&self.files, file)
    }

    /// Returns the ids of the loaded files, in the order they were loaded.
    pub fn loaded_ids(&self) -> impl Iterator<Item = crate::FileId> + use<> {
        (0..self.files.next_id()).map(crate::FileId)
    }

    /// Adds `file` to the loaded files and returns its id.
    pub fn push_loaded(&mut self, file: Loaded) -> crate::FileId {
        let id = crate::FileId(self.files.next_id());
        self.files.top().push(Arc::new(file));
        id
    }

    /// The source path the TASTy file that defines `s` records, if it is a library's.
    pub fn source_path(&self, s: super::SymbolId) -> Option<String> {
        let (file, _) = self.symbol(s).tree?;
        self.loaded(file).source_path()
    }

    /// Determines the source path and the sizes of the source's lines that loaded file `file`
    /// records, if it records both.
    pub fn file_source(&self, file: crate::FileId) -> Option<(String, Vec<u32>)> {
        let loaded = self.loaded(file);
        let tasty = Tasty::parse(&loaded.bytes).ok()?;
        let lines = crate::line_sizes(tasty.section("Positions")?.bytes).ok()?;
        Some((loaded.source_path()?, lines))
    }
}
