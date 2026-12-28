//! Puts the icon into the program on Windows. On macOS it is a file in the app.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        println!("cargo::rerun-if-changed=../../packaging/windows");
        embed_resource::compile(
            "../../packaging/windows/Qaraoke.rc",
            embed_resource::ParamsIncludeDirs(["../../packaging/windows"]),
        )
        .manifest_required()
        .expect("the icon is put into the program");
    }
}
