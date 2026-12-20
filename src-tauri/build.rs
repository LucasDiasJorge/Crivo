// Roda antes de compilar o app: lê tauri.conf.json, os ícones e as permissões
// (capabilities/) e gera o código que `tauri::generate_context!()` usa em main.rs.
fn main() {
    tauri_build::build()
}
