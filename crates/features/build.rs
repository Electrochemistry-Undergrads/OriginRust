// Cargo looks at build-dependencies only when a package has a build script.
fn main() {
    println!("cargo::rerun-if-changed=build.rs");
}
