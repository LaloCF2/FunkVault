// Evita una consola extra en Windows (solo aplica a escritorio).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    funkvault_lib::run()
}
