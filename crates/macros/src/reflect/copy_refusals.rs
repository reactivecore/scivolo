//! The refusals of `X.copy(original)(...)` of `quotes.reflect`.

use super::Refusal;
use super::tree_kinds::Kind;

/// Words the refusal of `X.copy` of a tree that is no `X`, for the `X` with kind number `asked`.
pub fn of_another_kind(asked: i32) -> Refusal {
    const NAMED: [(Kind, &str); 9] = [
        (Kind::Ident, "Ident.copy of another kind of tree"),
        (Kind::Select, "Select.copy of another kind of tree"),
        (Kind::Inlined, "Inlined.copy of another kind of tree"),
        (Kind::NamedArg, "NamedArg.copy of another kind of tree"),
        (Kind::This, "This.copy of another kind of tree"),
        (Kind::Super, "Super.copy of another kind of tree"),
        (Kind::Match, "Match.copy of another kind of tree"),
        (Kind::SummonFrom, "SummonFrom.copy of another kind of tree"),
        (Kind::Return, "Return.copy of another kind of tree"),
    ];
    let named = NAMED.iter().find(|(k, _)| *k as i32 == asked);
    Refusal::gap(named.map_or("X.copy of a tree of another kind than X", |&(_, text)| text))
}

/// Words the refusal of a copy of a tree of kind `kind` with other parts.
pub fn refused(kind: Kind) -> Refusal {
    Refusal::gap(match kind {
        Kind::Ident | Kind::TypeIdent => "Ident.copy or TypeIdent.copy under another name",
        Kind::Super => "Super.copy with other parts",
        Kind::Closure => "Closure.copy with other parts",
        Kind::Return => "Return.copy from another method",
        Kind::Inlined => "Inlined.copy with another call",
        Kind::Bind | Kind::Unapply | Kind::Alternatives => "a copy of a pattern with other parts",
        Kind::This => "This.copy with another qualifier",
        Kind::Import | Kind::Export | Kind::PackageClause => {
            "Import.copy or PackageClause.copy with other parts"
        }
        Kind::TypeDef | Kind::ValDef | Kind::DefDef | Kind::ClassDef => "a copy of a definition of this kind",
        k if k.is_type() => "a copy of a type tree with other parts",
        _ => "X.copy of a tree of this kind with other parts",
    })
}
