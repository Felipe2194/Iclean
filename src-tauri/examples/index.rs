use app_lib::library::{Index, ensure_structure};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(&args[0]);
    ensure_structure(&root).unwrap();
    let extra: Vec<PathBuf> = args[1..].iter().map(PathBuf::from).collect();
    let mut idx = Index::load(&root);
    let t = std::time::Instant::now();
    let mut roots = vec![root.clone()];
    roots.extend(extra);
    let s = idx.scan(&roots);
    idx.save(&root).unwrap();
    println!("{s:?} en {:.0}s", t.elapsed().as_secs_f32());
}
