fn main() {
    // .rar (UnRAR, en C++): la parte de C++ va DENTRO de la librería de la app.
    // Con libc++_shared.so aparte, la app se cerraba al abrir en algunos celulares.
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.contains("android") && std::env::var("CARGO_FEATURE_RAR").is_ok() {
        // cc-rs ya enlaza libc++_static (CXXSTDLIB=c++_static en el workflow);
        // aquí va lo que le falta (excepciones y RTTI de C++).
        println!("cargo:rustc-link-arg=-l:libc++abi.a");
    }
    tauri_build::build()
}
