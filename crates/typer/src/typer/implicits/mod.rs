//! Implicit search (dotty's `Implicits`, `Synthesizer`): implicit arguments, class tags, and
//! implicit conversions.

pub(super) mod alt_types;
mod as_good;
mod attempts;
pub(super) mod candidates;
mod capture;
mod clauses;
mod contextual;
mod covering;
mod dictionary;
mod discarded_vars;
mod divergence;
mod eligibility;
mod eligible_order;
mod explanation;
mod failed_inlines;
mod false_deps;
mod flipped;
mod function_goals;
mod history;
mod import_suggestions;
pub(super) mod imported;
mod measures;
mod member_names;
mod memos;
mod misfits;
mod nested_code;
mod not_given;
mod offered;
mod opaque_scopes;
mod parts;
mod rank;
pub(super) mod ranking;
mod receiver_capture;
mod scope;
mod scope_paths;
mod search;
mod search_limit;
pub(crate) mod synthesis;
mod too_late;
mod unsettled;
mod using_args;
mod views;

pub use attempts::{CANDIDATE_OUTSIDE, NESTED_OUTSIDE};
pub use clauses::{
    SelectionProto, summoned_expansion_failure_text, summoned_not_found_text, summoned_unsynthesized_text,
};
pub use explanation::search_explanation;
pub use false_deps::method_without_false_deps;
pub use history::{History, Snapshot};
pub use memos::ImplicitMemos;
pub use misfits::{MISFITS, NOT_FOUND, OTHER_ELEMENTS, OTHER_TYPE, OUTSIDE_BOUNDS, OUTSIDE_GENERIC_BOUNDS};
pub use search::AMBIGUOUS;
pub use synthesis::{
    CLASS_TAG_GAPS, CompanionMirror, SYNTHESIZED, class_through_opaque, has_stable_erasure, translucent,
};
pub use unsettled::{dealiased_parts, open_upper_bound};
pub use views::{CallArg, Goal, QualifierView, Viewed, is_plain_arg};
