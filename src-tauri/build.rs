fn main() {
    // .rar (UnRAR, en C++): la parte de C++ va DENTRO de la librería de la app.
    // Con libc++_shared.so aparte, la app se cerraba al abrir en algunos celulares.
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.contains("android") && std::env::var("CARGO_FEATURE_RAR").is_ok() {
        // La librería de C++ completa (texto, listas…) y su base (excepciones, RTTI).
        // El enlazador de Android deja funciones sin resolver sin avisar; por eso van explícitas.
        println!("cargo:rustc-link-arg=-l:libc++_static.a");
        println!("cargo:rustc-link-arg=-l:libc++abi.a");
    }
    tauri_build::build()
}
