// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymUtils.scala
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! Which definitions are `@experimental` or `@preview`, and which owners are in their scope.

use names::name_kinds::DEFAULT_GETTER;
use tasty::defn::{EXPERIMENTAL, PREVIEW};
use tasty::tags::HASDEFAULT;
use tasty::{Kind, SymbolId, Universe};

/// The annotation that restricts the uses of a definition.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mark {
    Experimental,
    Preview,
}

impl Mark {
    /// Names the annotation class in full.
    pub fn class(self) -> &'static str {
        match self {
            Mark::Experimental => EXPERIMENTAL,
            Mark::Preview => PREVIEW,
        }
    }

    /// Names the annotation as a message shows it.
    pub fn shown(self) -> &'static str {
        match self {
            Mark::Experimental => "experimental",
            Mark::Preview => "preview",
        }
    }

    /// Tells where a definition with this mark may be used (dotty's `experimentalUseSite`,
    /// `previewUseSite`), `which` naming what is used.
    pub fn use_site(self, which: &str) -> String {
        match self {
            Mark::Experimental => format!(
                "Experimental {which} may only be used under experimental mode:\n  1. in a definition \
                 marked as @experimental, or\n  2. an experimental feature is imported at the package \
                 level, or\n  3. compiling with the -experimental compiler flag.\n"
            ),
            Mark::Preview => {
                format!("Preview {which} may only be used when compiling with the `-preview` compiler flag")
            }
        }
    }
}

/// Determines the symbol whose annotation marks `s` itself: `s`, or for an object or its class
/// the companion class, which dotty's `annotateExperimentalCompanion` copies `@experimental` from.
pub fn marked_by(u: &mut Universe, s: SymbolId, mark: Mark) -> Option<SymbolId> {
    if u.is_annotated(s, mark.class()) {
        return Some(s);
    }
    if mark != Mark::Experimental {
        return None;
    }
    let class = if u.is_module(s) { u.module_class(s)? } else { s };
    let companion = u.is_module_class(class).then(|| u.companion_class(class)).flatten()?;
    u.is_annotated(companion, mark.class()).then_some(companion)
}

/// Determines whether `s` or its owner, a class, carries `mark` (dotty's `isExperimental`,
/// `isPreview`).
pub fn is_marked(u: &mut Universe, s: SymbolId, mark: Mark) -> bool {
    marked_by(u, s, mark).is_some() || class_owner(u, s).is_some_and(|o| marked_by(u, o, mark).is_some())
}

/// Determines whether code owned by `s` may use definitions with `mark`: `s` or an owner up to
/// the package carries it, or is the default getter of a method that does (dotty's
/// `isInExperimentalScope`, `isInPreviewScope`).
pub fn in_scope(u: &mut Universe, s: SymbolId, mark: Mark) -> bool {
    let mut at = Some(s);
    while let Some(s) = at {
        if marked_by(u, s, mark).is_some() || is_default_getter_of_marked(u, s, mark) {
            return true;
        }
        if u.symbol(s).kind == Kind::Package {
            return false;
        }
        at = u.symbol(s).owner;
    }
    false
}

/// Whether `s` is a default getter in a class, the one method of its name there with default
/// parameters carries `mark`.
fn is_default_getter_of_marked(u: &mut Universe, s: SymbolId, mark: Mark) -> bool {
    let Some((method, _)) = u.symbol(s).name.split_once(DEFAULT_GETTER) else { return false };
    let method = method.to_owned();
    let Some(class) = class_owner(u, s) else { return false };
    let methods: Vec<SymbolId> = u
        .decls_named(class, method.as_str())
        .into_iter()
        .filter(|&m| u.symbol(m).kind == Kind::Def && has_default_params(u, m))
        .collect();
    matches!(methods[..], [m] if is_marked(u, m, mark))
}

/// Whether method `m` has a parameter with a default value (dotty's `HasDefaultParams`).
fn has_default_params(u: &mut Universe, m: SymbolId) -> bool {
    let params = u.decls(m).unwrap_or_default();
    params.into_iter().any(|p| u.symbol(p).kind == Kind::Param && u.symbol(p).flags.has(HASDEFAULT))
}

fn class_owner(u: &Universe, s: SymbolId) -> Option<SymbolId> {
    u.symbol(s).owner.filter(|&o| u.is_class(o))
}

/// Determines the message of the `mark` annotation on `s`, `: message` if it has a non-empty one.
pub fn message(u: &mut Universe, s: SymbolId, mark: Mark) -> String {
    let text = match u.symbol(s).tree {
        Some(_) => u.annotation_string(s, mark.class()),
        None => {
            let class = u.annotations(s).iter().copied().find(|&c| u.full_name(c) == mark.class());
            class.and_then(|c| u.annotation_strings(s, c).first().cloned().flatten())
        }
    };
    text.filter(|t| !t.is_empty()).map(|t| format!(": {t}")).unwrap_or_default()
}
