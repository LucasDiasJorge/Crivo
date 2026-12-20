// No PC (para testar a tela do celular numa janela): `cargo run` ou `npx tauri dev`
// dentro de mobile/. No Android, quem entra é `run()` em lib.rs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    crivo_mobile_lib::run()
}
