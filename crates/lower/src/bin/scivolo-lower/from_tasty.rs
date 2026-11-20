use lower::FromTasty;
use std::path::{Path, PathBuf};
use std::time::Instant;
use tasty::Universe;

/// Writes the NIR files lowered from the TASTy files of top-level names `tops` in `jars` under
/// `out`, emptied first, printing each file's name and each TASTy file's time; prints the
/// refusals and fails if there are any.
pub fn write(jars: &[PathBuf], tops: &[String], out: &Path) -> ! {
    let opened = Instant::now();
    let mut open = || Universe::open(jars).expect("opening the library");
    drop(open());
    eprintln!("universe: {} ms", opened.elapsed().as_millis());
    let _ = std::fs::remove_dir_all(out);
    let mut refused = false;
    for top in tops {
        let started = Instant::now();
        match FromTasty::new(&mut open).compile(top) {
            Ok(files) => {
                files.iter().for_each(|f| println!("{}.nir", f.name));
                lower::output::write_nir(files, out).unwrap_or_else(|e| super::fail(&format!("writing {e}")));
            }
            Err(r) => {
                eprintln!("{}", r.what);
                refused = true;
            }
        }
        eprintln!("{top}: {} ms", started.elapsed().as_millis());
    }
    std::process::exit(i32::from(refused))
}
