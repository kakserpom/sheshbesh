//! Конвертирует обученные MLP-модели f32 → f16 для встраивания в AI-воркер.
//!
//! Читает `frontend/src/{model,model_3p,model_4p,model_4p_teams}.bin` (f32 LE) и
//! пишет f16-копии в `frontend/ai-worker/models/*_f16.bin` (f16 LE). Воркер
//! декодирует их обратно в f32 ручной функцией `f16_to_f32` (см.
//! `frontend/ai-worker/src/lib.rs`), так что формат — стандартный IEEE-754 binary16.
//!
//! Запуск: `cargo run --release --example export_f16`
//! Валидация силы: `cargo run --release --example check_f16 400 3`

use half::f16;
use std::fs;
use std::io::Write;

fn convert(f32_path: &str, f16_path: &str) {
    let bytes = fs::read(f32_path).unwrap_or_else(|e| panic!("read {f32_path}: {e}"));
    assert!(
        bytes.len() % 4 == 0,
        "{f32_path}: длина не кратна 4 (f32)",
    );
    let floats: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();

    let mut out = Vec::with_capacity(floats.len() * 2);
    for f in &floats {
        out.extend_from_slice(&f16::from_f32(*f).to_le_bytes());
    }
    if let Some(parent) = std::path::Path::new(f16_path).parent() {
        fs::create_dir_all(parent).ok();
    }
    let mut file = fs::File::create(f16_path).unwrap_or_else(|e| panic!("create {f16_path}: {e}"));
    file.write_all(&out).unwrap_or_else(|e| panic!("write {f16_path}: {e}"));
    println!(
        "{f32_path}: {} весов, {} байт → {f16_path}: {} байт",
        floats.len(),
        floats.len() * 4,
        out.len(),
    );
}

fn main() {
    for f32_name in ["model", "model_3p", "model_4p", "model_4p_teams"] {
        convert(
            &format!("frontend/src/{f32_name}.bin"),
            &format!("frontend/ai-worker/models/{f32_name}_f16.bin"),
        );
    }
}
