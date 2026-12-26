fn main() {
    println!("cargo:rerun-if-changed=res");
    embed_resource::compile_for("res/app.rc", ["RustyBar"], embed_resource::NONE).manifest_required().unwrap();
}
