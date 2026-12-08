//! Java's `Character` predicates that decide which names the compiler encodes.

use unicode_general_category::{GeneralCategory as G, get_general_category};

/// Java's `Character.isJavaIdentifierStart`.
pub fn is_java_identifier_start(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::UppercaseLetter
            | G::LowercaseLetter
            | G::TitlecaseLetter
            | G::ModifierLetter
            | G::OtherLetter
            | G::CurrencySymbol
            | G::ConnectorPunctuation
            | G::LetterNumber
    )
}

/// Java's `Character.isJavaIdentifierPart`.
pub fn is_java_identifier_part(c: char) -> bool {
    matches!(
        get_general_category(c),
        G::UppercaseLetter
            | G::LowercaseLetter
            | G::TitlecaseLetter
            | G::ModifierLetter
            | G::OtherLetter
            | G::CurrencySymbol
            | G::ConnectorPunctuation
            | G::DecimalNumber
            | G::LetterNumber
            | G::SpacingMark
            | G::NonspacingMark
    ) || is_identifier_ignorable(c)
}

/// Java's `Character.isIdentifierIgnorable`.
pub fn is_identifier_ignorable(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{8}' | '\u{E}'..='\u{1B}' | '\u{7F}'..='\u{9F}')
        || !c.is_ascii() && get_general_category(c) == G::Format
}
