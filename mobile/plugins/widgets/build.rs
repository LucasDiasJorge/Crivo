// Diz ao Tauri onde está a biblioteca Android do plugin. Nenhum comando é
// chamado pelo JavaScript (a lista é vazia): o app chama `atualizar` pelo Rust.
fn main() {
    tauri_plugin::Builder::new(&[]).android_path("android").build();
}
