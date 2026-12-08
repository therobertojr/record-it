// Evita o aviso de "unused crate" no Windows quando o binário é
// construído em modo release (padrão do scaffold Tauri 2).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    record_it_lib::run();
}
