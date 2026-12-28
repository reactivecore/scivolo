// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Arguments put in the order of the parameters they name (dotty's `Application.reorder`).

use rustc_hash::{FxHashMap, FxHashSet};
use typer::Refusal;

const UNKNOWN: Refusal = Refusal::dotty_error("Select.overloaded with an unknown argument name");
const TWICE: Refusal = Refusal::dotty_error("Select.overloaded with an argument given twice");

/// The refusal of an argument without a name after a named one that is out of place.
pub const AFTER_NAMED: Refusal =
    Refusal::dotty_error("Select.overloaded with a positional argument after a named one");

/// An argument with the name it is given by, if any.
#[derive(Clone, Debug)]
pub struct Argument<T> {
    pub name: Option<String>,
    pub value: T,
}

/// Puts the arguments `args` of a method with parameters `params` in their order, `None` where a
/// parameter before the last one given has no argument; those past the parameters stay last.
/// Refuses, as dotty does, a name `params` lacks, a parameter given twice, and an argument without
/// a name after one out of place.
pub fn reordered<T: Copy>(params: &[String], args: &[Argument<T>]) -> Result<Vec<Option<T>>, Refusal> {
    let is_param = |i: usize, name: &String| params.get(i) == Some(name);
    let in_place =
        args.iter().enumerate().take_while(|(i, a)| a.name.as_ref().is_none_or(|n| is_param(*i, n))).count();
    let mut ordered: Vec<Option<T>> = args[..in_place].iter().map(|a| Some(a.value)).collect();
    let mut rest = args[in_place..].iter().peekable();
    let mut unseen: FxHashMap<&String, T> =
        rest.clone().filter_map(|a| Some((a.name.as_ref()?, a.value))).collect();
    let (mut taken, mut missing) = (FxHashSet::default(), false);

    loop {
        if let Some((name, value)) = params.get(ordered.len()).and_then(|p| unseen.remove_entry(p)) {
            ordered.push(Some(value));
            taken.insert(name);
            continue;
        }
        let Some(next) = rest.peek() else { return Ok(ordered) };
        match &next.name {
            Some(name) if taken.remove(name) => {
                rest.next();
            }
            Some(name) if ordered.len() < params.len() && unseen.contains_key(name) => {
                ordered.push(None);
                missing = true;
            }
            Some(name) => return Err(if params.contains(name) { TWICE } else { UNKNOWN }),
            None if missing || !taken.is_empty() => return Err(AFTER_NAMED),
            None => {
                ordered.push(Some(next.value));
                rest.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Orders arguments written as `name=value` or `value`, `_` for a missing one.
    fn order(args: &str) -> Result<String, Refusal> {
        let params = ["a", "b", "c"].map(str::to_owned);
        let args: Vec<Argument<&str>> = (args.split(' '))
            .map(|a| match a.split_once('=') {
                Some((name, value)) => Argument { name: Some(name.to_owned()), value },
                None => Argument { name: None, value: a },
            })
            .collect();
        let ordered = reordered(&params, &args)?;
        Ok(ordered.into_iter().map(|o| o.unwrap_or("_")).collect::<Vec<_>>().join(" "))
    }

    /// Orders arguments as dotty does.
    #[test]
    fn orders_named_arguments() {
        for (args, ordered) in [
            ("1 2 3", "1 2 3"),
            ("c=3 a=1 b=2", "1 2 3"),
            ("1 c=3", "1 _ 3"),
            ("a=1 2", "1 2"),
            ("1 c=3 b=2", "1 2 3"),
            ("1 2 3 4", "1 2 3 4"),
        ] {
            assert_eq!(order(args).as_deref(), Ok(ordered), "{args}");
        }
        for (args, refusal) in
            [("d=1", UNKNOWN), ("1 a=2", TWICE), ("a=1 a=2", TWICE), ("b=2 3", AFTER_NAMED)]
        {
            assert_eq!(order(args), Err(refusal), "{args}");
        }
    }
}
