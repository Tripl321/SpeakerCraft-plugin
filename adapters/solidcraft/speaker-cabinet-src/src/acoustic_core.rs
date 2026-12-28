//! Gemensam native akustikkärna för basreflexlådor.
//!
//! Detta är SolidCrafts Rust-motsvarighet till InventCrafts
//! `adapters/inventcraft/speaker_cabinet/acoustic_core.py`. Kontraktet och golden-vektorerna finns i
//! `acoustic-core/CONTRACT.md` och `acoustic-core/vectors.json` i repoets rot. Planner, validering, dialog och CAD ligger i `lib.rs`.
//!
//! Portformlerna (Helmholtz, ändkorrektion 0,732·d och luftens ljudhastighet vid
//! 20 °C / 30 % RF / 101 325 Pa) är porterade från OpenISD, MIT License,
//! Copyright (c) 2026 OpenISD contributors:
//! <https://github.com/Johnlon/openisd> (`packages/design/engine/vent/VentEngine.ts`, `air.ts`).

use std::f64::consts::{FRAC_PI_4, PI};

/// Ljudhastighet i luft, m/s (OpenISD:s referensluft: 20 °C, 30 % relativ fuktighet, 101 325 Pa).
pub const C_AIR: f64 = 343.684;
/// WinISD/OpenISD:s ändkorrektion per öppen portände, gånger portens diameter.
pub const END_CORRECTION: f64 = 0.732;
/// Uppskattad elementvolym: en cylinder under hålet, 0,2·håldiametern djup.
pub const DRIVER_DEPTH_RATIO: f64 = 0.2;

pub fn driver_displacement_mm3(cutout_mm: f64) -> f64 {
    FRAC_PI_4 * cutout_mm * cutout_mm * (DRIVER_DEPTH_RATIO * cutout_mm)
}

/// Polynomet D(z) i |H|² = z⁴ / D(z), z = (f/Fs)²: [d3, d2, d1, d0].
fn den_coeffs(qts: f64, alpha: f64, h: f64) -> [f64; 4] {
    let a = 1.0 + alpha + h * h;
    let inv_q2 = 1.0 / (qts * qts);
    let h2 = h * h;
    [ -2.0 * a + inv_q2,
      a * a + 2.0 * h2 * (1.0 - inv_q2),
      -2.0 * a * h2 + h2 * h2 * inv_q2,
      h2 * h2 ]
}

fn den(c: &[f64; 4], z: f64) -> f64 {
    (((z + c[0]) * z + c[1]) * z + c[2]) * z + c[3]
}

/// |H|² för basreflexen vid normaliserad frekvens y = f/Fs.
pub fn vented_mag2(qts: f64, alpha: f64, h: f64, y: f64) -> f64 {
    let z = y * y;
    z.powi(4) / den(&den_coeffs(qts, alpha, h), z)
}

/// Största förstärkningen över passbandet (0 dB), dB.
pub fn vented_peak_db(qts: f64, alpha: f64, h: f64) -> f64 {
    let c = den_coeffs(qts, alpha, h);
    let roots = positive_cubic_roots(c[0], 2.0 * c[1], 3.0 * c[2], 4.0 * c[3]);
    let mut peak = 1.0_f64;
    for z in roots {
        let d = den(&c, z);
        if d > 0.0 {
            peak = peak.max(z.powi(4) / d);
        }
    }
    10.0 * peak.log10()
}

/// Lägsta frekvens (f/Fs) där basreflexen når −3 dB, från undertryckt till passband.
/// Returnerar `NaN` om ingen korsning hittas i sökintervallet.
pub fn vented_f3_ratio(qts: f64, alpha: f64, h: f64) -> f64 {
    let mag2 = |y: f64| vented_mag2(qts, alpha, h, y);
    let mut y = 0.002_f64;
    while y < 1000.0 {
        let next = y * 1.01;
        if mag2(next) >= 0.5 {
            let (mut lo, mut hi) = (y, next);
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if mag2(mid) < 0.5 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            return 0.5 * (lo + hi);
        }
        y = next;
    }
    f64::NAN
}

/// Portens area, m².
pub fn port_area_m2(diameter_m: f64) -> f64 {
    FRAC_PI_4 * diameter_m * diameter_m
}

/// Fysisk portlängd i meter för given lådvolym, avstämning och portdiameter; `count` identiska rör.
/// Kan bli negativ: då räcker inte ändkorrektionen till för avstämningen (porten för liten).
/// Ändkorrektionen dras av en gång, oberoende av `count`, som i OpenISD.
pub fn port_length_m(vb_m3: f64, fb_hz: f64, port_diameter_m: f64, count: u32) -> f64 {
    let sp = port_area_m2(port_diameter_m);
    let wb = 2.0 * PI * fb_hz;
    C_AIR * C_AIR * count as f64 * sp / (wb * wb * vb_m3) - END_CORRECTION * port_diameter_m
}

/// Största portdiameter (m) vars portlängd ryms inom `depth_m`, för ett rör.
pub fn max_port_diameter_for_depth(depth_m: f64, vb_m3: f64, fb_hz: f64) -> f64 {
    let wb = 2.0 * PI * fb_hz;
    let a = C_AIR * C_AIR * PI / (4.0 * wb * wb * vb_m3);
    (END_CORRECTION + (END_CORRECTION * END_CORRECTION + 4.0 * a * depth_m).sqrt()) / (2.0 * a)
}

/// Portens area i förhållande till elementens totala membranarea (för varning om blåsljud).
pub fn port_area_ratio(port_diameter_m: f64, count: u32, sd_eff_m2: f64) -> f64 {
    count as f64 * port_area_m2(port_diameter_m) / sd_eff_m2
}

/// Exponentialhornets flarekonstant för målcutoff Fc, 1/m.
pub fn horn_flare_constant_per_m(fc_hz: f64) -> f64 {
    if !fc_hz.is_finite() || fc_hz <= 0.0 {
        return f64::NAN;
    }
    4.0 * PI * fc_hz / C_AIR
}

/// Minsta mynningarea för full space vid målcutoff Fc, m².
pub fn horn_mouth_area_m2(fc_hz: f64) -> f64 {
    if !fc_hz.is_finite() || fc_hz <= 0.0 {
        return f64::NAN;
    }
    (C_AIR / (2.0 * fc_hz)).powi(2) / PI
}

/// Längd för ett konsistent exponentialhorn. Noll eller negativ längd betyder
/// att mynningarean inte är större än halsarean; planner avvisar det läget.
pub fn horn_length_m(fc_hz: f64, throat_area_m2: f64) -> f64 {
    if !fc_hz.is_finite() || !throat_area_m2.is_finite() || fc_hz <= 0.0 || throat_area_m2 <= 0.0 {
        return f64::NAN;
    }
    let mouth_area = horn_mouth_area_m2(fc_hz);
    let flare = horn_flare_constant_per_m(fc_hz);
    (mouth_area / throat_area_m2).ln() / flare
}

/// Inversen av `horn_flare_constant_per_m`, Fc i Hz. Används av golden-vektorerna
/// även när plannern bara behöver framåtriktade hornformler.
#[allow(dead_code)]
pub fn horn_cutoff_hz(flare_constant_per_m: f64) -> f64 {
    if !flare_constant_per_m.is_finite() || flare_constant_per_m <= 0.0 {
        return f64::NAN;
    }
    C_AIR * flare_constant_per_m / (4.0 * PI)
}

/// Reella positiva rötter till a·z³ + b·z² + c·z + d = 0, via monotoniskt intervall och bisektion.
fn positive_cubic_roots(a: f64, b: f64, c: f64, d: f64) -> Vec<f64> {
    let scale = a.abs().max(b.abs()).max(c.abs()).max(d.abs());
    if scale == 0.0 {
        return Vec::new();
    }
    if a.abs() <= 1e-13 * scale {
        return positive_quadratic_roots(b, c, d);
    }
    let f = |z: f64| ((a * z + b) * z + c) * z + d;
    let mut cuts = vec![0.0];
    let disc = 4.0 * b * b - 12.0 * a * c;
    if disc > 0.0 {
        let r = disc.sqrt();
        for z in [(-2.0 * b - r) / (6.0 * a), (-2.0 * b + r) / (6.0 * a)] {
            if z > 0.0 {
                cuts.push(z);
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    let bound = 1.0 + b.abs().max(c.abs()).max(d.abs()) / a.abs();
    cuts.push(bound);
    let mut roots = Vec::new();
    for w in cuts.windows(2) {
        let (lo, hi) = (w[0], w[1]);
        if hi <= lo {
            continue;
        }
        let (flo, fhi) = (f(lo), f(hi));
        if flo == 0.0 {
            if lo > 0.0 {
                roots.push(lo);
            }
            continue;
        }
        if (flo < 0.0) == (fhi < 0.0) {
            continue;
        }
        let (mut l, mut r, mut fl) = (lo, hi, flo);
        for _ in 0..80 {
            let mid = 0.5 * (l + r);
            let fm = f(mid);
            if (fl < 0.0) == (fm < 0.0) {
                l = mid;
                fl = fm;
            } else {
                r = mid;
            }
        }
        roots.push(0.5 * (l + r));
    }
    roots
}

fn positive_quadratic_roots(a: f64, b: f64, c: f64) -> Vec<f64> {
    let scale = a.abs().max(b.abs()).max(c.abs());
    if scale == 0.0 {
        return Vec::new();
    }
    if a.abs() <= 1e-13 * scale {
        if b.abs() <= 1e-13 * scale {
            return Vec::new();
        }
        let z = -c / b;
        return if z > 0.0 { vec![z] } else { Vec::new() };
    }
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return Vec::new();
    }
    let r = disc.sqrt();
    let mut out = Vec::new();
    for z in [(-b - r) / (2.0 * a), (-b + r) / (2.0 * a)] {
        if z > 0.0 && out.iter().all(|&o: &f64| (o - z).abs() > 1e-9 * o.max(z)) {
            out.push(z);
        }
    }
    out
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    use serde_json::Value;

    const VECTORS: &str = include_str!("../../../../acoustic-core/vectors.json");

    fn number(args: &Value, name: &str) -> f64 {
        args[name]
            .as_f64()
            .unwrap_or_else(|| panic!("missing numeric argument {name}"))
    }

    fn count(args: &Value, name: &str) -> u32 {
        args[name]
            .as_u64()
            .unwrap_or_else(|| panic!("missing integer argument {name}")) as u32
    }

    #[test]
    fn horn_invalid_inputs_and_non_expanding_geometry_are_explicit() {
        assert!(horn_flare_constant_per_m(0.0).is_nan());
        assert!(horn_mouth_area_m2(f64::NAN).is_nan());
        assert!(horn_length_m(100.0, 0.0).is_nan());
        assert!(horn_cutoff_hz(-1.0).is_nan());
        assert!(horn_length_m(500.0, 0.22) < 0.0);
        assert_eq!(horn_length_m(100.0, horn_mouth_area_m2(100.0)), 0.0);
    }

    #[test]
    fn golden_vectors_match_shared_contract() {
        let document: Value = serde_json::from_str(VECTORS).expect("valid vectors JSON");
        let vectors = document["vectors"]
            .as_array()
            .expect("vectors must be an array");
        assert!(!vectors.is_empty());

        for vector in vectors {
            let function = vector["function"]
                .as_str()
                .expect("vector function must be a string");
            let args = &vector["args"];
            let actual = match function {
                "driver_displacement_mm3" => {
                    driver_displacement_mm3(number(args, "cutout_mm"))
                }
                "port_area_m2" => port_area_m2(number(args, "diameter_m")),
                "port_area_ratio" => port_area_ratio(
                    number(args, "diameter_m"),
                    count(args, "count"),
                    number(args, "sd_eff_m2"),
                ),
                "port_length_m" => port_length_m(
                    number(args, "vb_m3"),
                    number(args, "fb_hz"),
                    number(args, "diameter_m"),
                    count(args, "count"),
                ),
                "max_port_diameter_for_depth" => max_port_diameter_for_depth(
                    number(args, "depth_m"),
                    number(args, "vb_m3"),
                    number(args, "fb_hz"),
                ),
                "vented_mag2" => vented_mag2(
                    number(args, "qts"),
                    number(args, "alpha"),
                    number(args, "h"),
                    number(args, "y"),
                ),
                "vented_peak_db" => {
                    vented_peak_db(number(args, "qts"), number(args, "alpha"), number(args, "h"))
                }
                "vented_f3_ratio" => {
                    vented_f3_ratio(number(args, "qts"), number(args, "alpha"), number(args, "h"))
                }
                "horn_flare_constant_per_m" => {
                    horn_flare_constant_per_m(number(args, "fc_hz"))
                }
                "horn_mouth_area_m2" => horn_mouth_area_m2(number(args, "fc_hz")),
                "horn_length_m" => horn_length_m(
                    number(args, "fc_hz"),
                    number(args, "throat_area_m2"),
                ),
                "horn_cutoff_hz" => {
                    horn_cutoff_hz(number(args, "flare_constant_per_m"))
                }
                other => panic!("unknown contract function {other}"),
            };
            let expected = vector["expected"]
                .as_f64()
                .expect("vector expected value must be numeric");
            let tolerance = vector["abs_tol"]
                .as_f64()
                .expect("vector tolerance must be numeric");
            assert!(
                (actual - expected).abs() <= tolerance,
                "{}: actual={actual}, expected={expected}, tolerance={tolerance}",
                vector["id"].as_str().expect("vector id must be a string")
            );
        }
    }
}
