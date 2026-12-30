//! A backend's generation that panics on a class refuses the class's file; the other files compile.

mod snippet;

use snippet::jars;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::tpd::{TNodeId, Tree};

/// Collects the top-level class definitions of `t`.
fn top_level_classes(l: &lower::Lower, t: TNodeId, out: &mut Vec<TNodeId>) {
    match *l.tpd.tree(t) {
        Tree::PackageDef { stats, .. } => {
            l.tpd.items(stats).iter().for_each(|&s| top_level_classes(l, s, out))
        }
        Tree::TypeDef { .. } => out.push(t),
        _ => {}
    }
}

#[test]
fn a_panic_generating_a_class_refuses_its_file() {
    let Some(jars) = jars() else { return };
    let sources = [
        SourceFile::new("a.scala", "object A { def f: Int = 1 }"),
        SourceFile::new("boom.scala", "class Boom"),
        SourceFile::new("c.scala", "object C { def h: Int = A.f }"),
    ];
    let generate = |l: &mut lower::Lower, root, _| {
        let mut classes = Vec::new();
        top_level_classes(l, root, &mut classes);
        let mut files = Vec::new();
        for class in classes {
            let at = l.tpd.span(class);
            let file = l.sources.index(at.point());
            let name = l.sources.files()[file].1.name.clone();
            files.push(lower::refusing_panics(at, "this class", || match name.as_str() {
                "boom.scala" => panic!("generating Boom"),
                _ => Ok(name),
            })?);
        }
        Ok(files)
    };
    let mut open = || Universe::open(&jars).unwrap();
    let backend = (lower::Backend::Native, generate);
    let isolated = lower::compile_isolated(
        &mut open,
        &sources,
        (Config::from_options(&[]), &lower::MetUniques::default()),
        None,
        backend,
    )
    .unwrap_or_else(|r| panic!("{}", r.what));
    let refused: Vec<&str> = isolated.refused.iter().map(|r| r.file.as_str()).collect();
    assert_eq!(refused, ["boom.scala"]);
    let what = &isolated.refused[0].refusal.what;
    assert!(
        what.contains("this class, whose generation panicked: generating Boom at boom.scala:1:6"),
        "{what}"
    );
    assert!(isolated.out.iter().any(|f| f == "a.scala") && isolated.out.iter().any(|f| f == "c.scala"));
}
