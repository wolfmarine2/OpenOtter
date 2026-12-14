fn main() {
    // Adding a new module to the embedded Web UI must also trigger a rebuild.
    println!("cargo:rerun-if-changed=../web");
}
