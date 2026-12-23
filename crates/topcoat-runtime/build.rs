/// Cargo only provides `OUT_DIR` to crates that have a build script.
fn main() {
    println!("cargo::rerun-if-changed=build.rs");
}
