//! Akustik för slutna och basreflexlådor enligt Thiele/Small (förlustfri 4:e ordningens modell).
//!
//! Delade rena akustikfunktioner ligger i `acoustic_core.rs` och re-exporteras här så att
//! befintliga `sim::`-importörer i `lib.rs` inte behöver ändras. Det gemensamma kontraktet med
//! InventCrafts Python-kärna och golden-vektorerna finns i `acoustic-core/` i repoets rot.
//! Sluten låda och `vented_optimal_h` är Rust-only tills InventCraft behöver dem.
//!
//! Portformlerna (Helmholtz, ändkorrektion 0,732·d och luftens ljudhastighet vid 20 °C / 30 % RF /
//! 101 325 Pa) är porterade från OpenISD, MIT License, Copyright (c) 2026 OpenISD contributors:
//! <https://github.com/Johnlon/openisd> (`packages/design/engine/vent/VentEngine.ts`, `air.ts`).

use std::f64::consts::FRAC_1_SQRT_2;
#[cfg(test)]
use std::f64::consts::FRAC_PI_4;

// Behåll sim:: imports stabila för den befintliga SolidCraft-adaptern.
pub use crate::acoustic_core::{
    driver_displacement_mm3, max_port_diameter_for_depth, port_area_ratio, port_length_m,
    vented_f3_ratio, vented_peak_db,
};
#[cfg(test)]
pub use crate::acoustic_core::{DRIVER_DEPTH_RATIO, END_CORRECTION, vented_mag2};

/// Högsta tillåtna puckel i basreflexens passband, dB. Större h (högre avstämning) ger lägre F3
/// men större puckel; vi tar största h som håller puckeln inom gränsen.
pub const RIPPLE_DB: f64 = 0.5;
const H_SEARCH_MAX: f64 = 8.0;
const H_STEP: f64 = 0.01;

#[derive(Debug, Clone, Copy)]
pub struct SealedResult {
    pub qtc: f64,
    pub fc_ratio: f64,
    pub f3_ratio: f64,
}

pub fn sealed(qts: f64, alpha: f64) -> SealedResult {
    let a = 1.0 + alpha;
    let fc_ratio = a.sqrt();
    let b = 2.0 * a - 1.0 / (qts * qts);
    let z = (-b + (b * b + 4.0 * a * a).sqrt()) / 2.0;
    SealedResult { qtc: qts * fc_ratio, fc_ratio, f3_ratio: z.sqrt() }
}

/// Toppen för den slutna lådans andra ordningens högerpass, dB över passbandet.
pub fn sealed_peak_db(qts: f64, alpha: f64) -> f64 {
    let qtc = qts * (1.0 + alpha).sqrt();
    if qtc <= FRAC_1_SQRT_2 {
        0.0
    } else {
        20.0 * (qtc / (1.0 - 1.0 / (4.0 * qtc * qtc)).sqrt()).log10()
    }
}

/// Optimal avstämning h = Fb/Fs för en given lådvolym (α = Vas_eff/Vb) och elementets Qts:
/// största h vars topp är högst `ripple_db` över passbandet. `None` när inte ens en sluten låda
/// (h → 0) håller sig under gränsen, dvs. lådan är för liten för basreflex.
pub fn vented_optimal_h(qts: f64, alpha: f64, ripple_db: f64) -> Option<f64> {
    if sealed_peak_db(qts, alpha) > ripple_db {
        return None;
    }
    let n = (H_SEARCH_MAX / H_STEP).round() as i32;
    let mut top = None;
    for i in (1..=n).rev() {
        if vented_peak_db(qts, alpha, i as f64 * H_STEP) <= ripple_db {
            top = Some(i);
            break;
        }
    }
    let (mut lo, mut hi) = match top {
        Some(i) if i == n => return Some(H_SEARCH_MAX),
        Some(i) => (i as f64 * H_STEP, (i + 1) as f64 * H_STEP),
        None => (0.0, H_STEP),
    };
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if vented_peak_db(qts, alpha, mid) <= ripple_db {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(lo)
}

/// B4-referens: exakt Butterworth-avstämning (Qts = 1/2,6131, α = √2, h = 1).
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b4_alignment_is_flat_and_minus3_at_fs() {
        let qts = 1.0 / 2.613125929752753_f64;
        let alpha = 2.0_f64.sqrt();
        assert!(vented_peak_db(qts, alpha, 1.0).abs() < 1e-6);
        assert!((vented_f3_ratio(qts, alpha, 1.0) - 1.0).abs() < 1e-6);
        let h = vented_optimal_h(qts, alpha, RIPPLE_DB).unwrap();
        assert!((h - 1.0564).abs() < 0.002, "h = {h}");
    }

    #[test]
    fn sealed_box_hand_calculation() {
        let r = sealed(0.45, 1.0);
        assert!((r.qtc - 0.45 * 2.0_f64.sqrt()).abs() < 1e-12);
        assert!((r.fc_ratio - 2.0_f64.sqrt()).abs() < 1e-12);
        assert!((r.f3_ratio - 1.588528).abs() < 1e-5, "f3 = {}", r.f3_ratio);
        // Vid f3 ska andra ordningens svar vara exakt −3 dB.
        let z = r.f3_ratio * r.f3_ratio;
        let mag2 = z * z / ((2.0 - z).powi(2) + z / (0.45 * 0.45));
        assert!((mag2 - 0.5).abs() < 1e-9);
    }

    #[test]
    fn sealed_peak_matches_closed_form() {
        // Qtc = 1 (Qts = 1/√2, α = 1): toppen är 20·log10(2/√3) ≈ 1,249 dB.
        let qts = FRAC_1_SQRT_2;
        assert!((sealed(0.45, 1.0).f3_ratio - 1.588528).abs() < 1e-5);
        assert!((sealed(qts, 1.0).qtc - 1.0).abs() < 1e-12);
        assert!((sealed_peak_db(qts, 1.0) - 1.249387).abs() < 1e-4);
        assert_eq!(sealed_peak_db(0.4, 0.0), 0.0);
    }

    #[test]
    fn vented_optimal_h_examples() {
        for (qts, alpha, expect) in [
            (0.45, 0.7, Some(0.8409)),
            (0.60, 0.7, Some(0.4864)),
            (0.40, 1.0, Some(0.9623)),
            (0.30, 2.0, Some(1.2746)),
            (0.20, 0.2, Some(0.4522)),
            (0.70, 0.7, None),
            (0.45, 4.0, None),
        ] {
            let h = vented_optimal_h(qts, alpha, RIPPLE_DB);
            match (h, expect) {
                (Some(h), Some(e)) => {
                    assert!((h - e).abs() < 0.002, "qts={qts} alpha={alpha}: h={h}, väntat {e}");
                    let peak = vented_peak_db(qts, alpha, h);
                    assert!(peak <= RIPPLE_DB + 1e-9, "peak={peak}");
                    assert!((peak - RIPPLE_DB).abs() < 0.002, "peak={peak}");
                }
                (None, None) => {}
                _ => panic!("qts={qts} alpha={alpha}: h={h:?}, väntat {expect:?}"),
            }
        }
    }

    #[test]
    fn vented_f3_examples() {
        for (qts, alpha, h, expect) in [
            (0.45, 0.7, 0.8410537, 0.73217),
            (0.60, 0.7, 0.4863863, 1.02143),
            (0.40, 1.0, 0.9622902, 0.86823),
            (0.30, 2.0, 1.2746133, 1.21505),
        ] {
            let f = vented_f3_ratio(qts, alpha, h);
            assert!((f - expect).abs() < 1e-4, "f3 = {f}, väntat {expect}");
            let mag2 = vented_mag2(qts, alpha, h, f);
            assert!((mag2 - 0.5).abs() < 1e-9, "mag2(f3) = {mag2}");
        }
    }

    #[test]
    fn port_area_ratio_matches_the_shared_contract() {
        let ratio = port_area_ratio(0.050, 2, 0.020);
        assert!((ratio - 0.19634954084936207).abs() < 1e-12, "ratio = {ratio}");
    }

    #[test]
    fn port_length_matches_openisd_vector() {
        // OpenISD: Vb = 20 L, Fb = 30 Hz, Ø50 mm, 1 rör → 289,775 mm; 2 rör → 616,150 mm.
        let l1 = port_length_m(0.020, 30.0, 0.050, 1);
        let l2 = port_length_m(0.020, 30.0, 0.050, 2);
        assert!((l1 - 0.2897748).abs() < 1e-5, "L1 = {l1}");
        assert!((l2 - 0.6161495).abs() < 1e-5, "L2 = {l2}");
        // Fördubblad area ger fördubblat massterm; ändkorrektionen är per rör.
        let mass = l1 + END_CORRECTION * 0.050;
        assert!((l2 - (2.0 * mass - END_CORRECTION * 0.050)).abs() < 1e-12);
    }

    #[test]
    fn max_port_diameter_inverts_port_length() {
        let (vb, fb, depth) = (0.0202, 34.4125, 0.254);
        let d = max_port_diameter_for_depth(depth, vb, fb);
        let l = port_length_m(vb, fb, d, 1);
        assert!((l - depth).abs() < 1e-9, "L = {l}, djup = {depth}");
    }

    #[test]
    fn driver_displacement_scales_with_cutout_cube() {
        let v145 = driver_displacement_mm3(145.0);
        assert!((v145 - FRAC_PI_4 * 145.0_f64.powi(3) * DRIVER_DEPTH_RATIO).abs() < 1e-6);
        assert!((v145 / 1e6 - 0.478877).abs() < 1e-5);
        assert!((driver_displacement_mm3(290.0) / v145 - 8.0).abs() < 1e-12);
    }
}
