fn main(){ if std::path::Path::new("tauri.conf.json").exists(){ tauri_build::build() } }
