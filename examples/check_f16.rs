//! Валидация f16-квантования MLP-моделей: не деградирует ли сила игры?
//!
//! Грузит эталонные f32-модели (`frontend/src/model*.bin`) и их f16-копии
//! (`frontend/ai-worker/models/*_f16.bin`, 2 байта на вес), играет голова-в-голову
//! по всем 4 режимам. Если f16-модель держит ~50% (равные стороны) — квантование
//! безопасно для AI-воркера.
//!
//! Запуск: `cargo run --release --example check_f16 [партий] [сидов]`

use sheshbesh::{
    FEATURES, Heuristic, MlpValue, Side, ValueAgent, match_winrate, winrate_ffa_vs,
    winrate_teams_vs,
};

struct Mode {
    name: &'static str,
    tag: &'static str,
    f32: &'static str,
    f16: &'static str,
    active: Vec<Side>,
    teams: bool,
}

/// Декод f16 (IEEE-754 binary16) → f32 по битовой формуле.
fn f16_to_f32(h: u16) -> f32 {
    let sign = (h >> 15) & 1;
    let exp = (h >> 10) & 0x1f;
    let frac = h & 0x3ff;
    let bits = if exp == 0 {
        if frac == 0 {
            (sign as u32) << 31
        } else {
            // субнормальное: нормализуем
            let mut e = 1u32;
            let mut m = frac as u32;
            while m & 0x400 == 0 {
                m <<= 1;
                e -= 1;
            }
            m &= 0x3ff;
            ((sign as u32) << 31) | ((127 - 15 + e) << 23) | (m << 13)
        }
    } else if exp == 0x1f {
        // inf/nan
        ((sign as u32) << 31) | 0x7f80_0000 | ((frac as u32) << 13)
    } else {
        ((sign as u32) << 31) | (((exp as u32) + 127 - 15) << 23) | ((frac as u32) << 13)
    };
    f32::from_bits(bits)
}

fn load_f32(path: &str) -> Option<MlpValue> {
    let bytes = std::fs::read(path).ok()?;
    let f: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    Some(MlpValue::from_floats(&f))
}

fn load_f16(path: &str) -> Option<MlpValue> {
    let bytes = std::fs::read(path).ok()?;
    let f: Vec<f32> = bytes
        .chunks_exact(2)
        .map(|c| f16_to_f32(u16::from_le_bytes([c[0], c[1]])))
        .collect();
    assert_eq!(
        f.len() % (FEATURES + 2),
        1,
        "длина f16-модели не согласована с FEATURES"
    );
    Some(MlpValue::from_floats(&f))
}

fn duel(a: &MlpValue, b: &MlpValue, mode: &Mode, games: usize, seed: u64) -> f64 {
    if mode.active.len() == 2 {
        let (aw, bw) = match_winrate(&mut ValueAgent(a), &mut ValueAgent(b), games, seed, 40_000);
        return aw as f64 / (aw + bw).max(1) as f64;
    }
    let (w, g) = if mode.teams {
        winrate_teams_vs(a, b, games, seed, 30_000)
    } else {
        winrate_ffa_vs(a, b, &mode.active, games, seed, 30_000)
    };
    w as f64 / g.max(1) as f64
}

fn vs_heuristic(m: &MlpValue, mode: &Mode, games: usize, seed: u64) -> f64 {
    if mode.active.len() == 2 {
        let (w, h) = match_winrate(&mut ValueAgent(m), &mut Heuristic, games, seed, 40_000);
        return w as f64 / (w + h).max(1) as f64;
    }
    let (w, g) = if mode.teams {
        sheshbesh::winrate_teams(m, games, seed, 30_000)
    } else {
        sheshbesh::winrate_ffa(m, &mode.active, games, seed, 30_000)
    };
    w as f64 / g.max(1) as f64
}

fn avg(f: impl Fn(u64) -> f64, base: u64, n: usize) -> f64 {
    let n = n.max(1);
    (0..n)
        .map(|i| f(base.wrapping_add((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))))
        .sum::<f64>()
        / n as f64
}

fn main() {
    let games: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(400);
    let n_seeds: usize = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(3);

    let modes = [
        Mode {
            name: "2p",
            tag: "",
            f32: "frontend/src/model.bin",
            f16: "frontend/ai-worker/models/model_f16.bin",
            active: vec![Side::A, Side::C],
            teams: false,
        },
        Mode {
            name: "3p",
            tag: "_3p",
            f32: "frontend/src/model_3p.bin",
            f16: "frontend/ai-worker/models/model_3p_f16.bin",
            active: vec![Side::A, Side::B, Side::C],
            teams: false,
        },
        Mode {
            name: "4p",
            tag: "_4p",
            f32: "frontend/src/model_4p.bin",
            f16: "frontend/ai-worker/models/model_4p_f16.bin",
            active: Side::ALL.to_vec(),
            teams: false,
        },
        Mode {
            name: "4p-teams",
            tag: "_4p_teams",
            f32: "frontend/src/model_4p_teams.bin",
            f16: "frontend/ai-worker/models/model_4p_teams_f16.bin",
            active: Side::ALL.to_vec(),
            teams: true,
        },
    ];

    println!("f16-валидация: f32 vs f16, голова-в-голову ({games} партий × {n_seeds} сидов)\n");
    for md in &modes {
        let (Some(a), Some(b)) = (load_f32(md.f32), load_f16(md.f16)) else {
            println!("{:>8}: пропуск — нет файлов", md.name);
            continue;
        };
        let base = 1_000;
        let d = avg(|s| duel(&a, &b, md, games, s), base, n_seeds);
        let ha = avg(|s| vs_heuristic(&a, md, games, s), base, n_seeds);
        let hb = avg(|s| vs_heuristic(&b, md, games, s), base, n_seeds);
        let fair = if md.active.len() == 2 || md.teams {
            50.0
        } else {
            100.0 / md.active.len() as f64
        };
        let verdict = if (d - fair / 100.0).abs() < 0.04 {
            "~равны (f16 безопасно)"
        } else if d > fair / 100.0 {
            "f32 сильнее"
        } else {
            "f16 сильнее(!)"
        };
        println!(
            "{:>8}: дуэль f16={:.1}% (честно {:.1}%) — {verdict}; vs эвристика f32={:.1}% f16={:.1}%",
            md.name,
            100.0 * d,
            fair,
            100.0 * ha,
            100.0 * hb,
        );
    }
}
