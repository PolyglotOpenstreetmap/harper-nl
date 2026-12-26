//! Writes the expanded dictionary to `pack/dutch.pack`, which `build.rs` bakes into the module.

fn main() {
    let pack = harper_nl::spell::bake_pack();
    std::fs::create_dir_all("pack").unwrap();
    std::fs::write("pack/dutch.pack", &pack).unwrap();
    println!("pack/dutch.pack: {} bytes", pack.len());
}
