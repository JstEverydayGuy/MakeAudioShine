fn main() {
    println!("cargo:rerun-if-changed=assets/windows-icon.rc");
    println!("cargo:rerun-if-changed=assets/make-audio-shine.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/windows-icon.rc", embed_resource::NONE)
            .manifest_required()
            .expect("compile the Make Audio Shine Windows icon");
    }
}
