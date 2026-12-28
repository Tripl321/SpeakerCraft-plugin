import math
import unittest

from speaker_cabinet.acoustics import (
    DesignInput,
    design,
    driver_displacement_mm3,
    max_port_diameter_for_depth,
    port_area_ratio,
    port_length_m,
    vented_f3_ratio,
    vented_mag2,
    vented_peak_db,
    horn_cutoff_hz,
    horn_flare_constant_per_m,
    horn_length_m,
    horn_mouth_area_m2,
    horn_design,
)


def values(**changes):
    item = DesignInput()
    result = {name: getattr(item, name) for name in item.__dataclass_fields__}
    result.update(changes)
    return result


class AcousticReferenceTests(unittest.TestCase):
    def test_port_length_matches_openisd_vector(self):
        one = port_length_m(0.020, 30.0, 0.050, 1) * 1000
        two = port_length_m(0.020, 30.0, 0.050, 2) * 1000
        self.assertAlmostEqual(one, 289.7748, places=3)
        self.assertAlmostEqual(two, 616.1495, places=3)

    def test_b4_alignment_is_flat_and_minus3_at_fs(self):
        qts = 1.0 / 2.613125929752753
        alpha = math.sqrt(2.0)
        self.assertAlmostEqual(vented_peak_db(qts, alpha, 1.0), 0.0, places=6)
        self.assertAlmostEqual(vented_f3_ratio(qts, alpha, 1.0), 1.0, places=6)

    def test_vented_f3_examples(self):
        for qts, alpha, h, expected in [
            (0.45, 0.7, 0.8410537, 0.73217),
            (0.60, 0.7, 0.4863863, 1.02143),
            (0.40, 1.0, 0.9622902, 0.86823),
            (0.30, 2.0, 1.2746133, 1.21505),
        ]:
            with self.subTest(qts=qts, alpha=alpha, h=h):
                ratio = vented_f3_ratio(qts, alpha, h)
                self.assertLess(abs(ratio - expected), 1e-4)
                self.assertLess(abs(vented_mag2(qts, alpha, h, ratio) - 0.5), 1e-9)

    def test_max_port_diameter_inverts_port_length(self):
        vb, fb, depth = 0.0202, 34.4125, 0.254
        diameter = max_port_diameter_for_depth(depth, vb, fb)
        length = port_length_m(vb, fb, diameter, 1)
        self.assertLess(abs(length - depth), 1e-9)

    def test_driver_displacement_scales_with_cutout_cube(self):
        at_145 = driver_displacement_mm3(145.0)
        self.assertLess(abs(at_145 / 1e6 - 0.478877), 1e-5)
        self.assertLess(abs(driver_displacement_mm3(290.0) / at_145 - 8.0), 1e-12)

    def test_port_area_ratio_matches_the_shared_contract(self):
        self.assertAlmostEqual(
            port_area_ratio(0.050, 2, 0.020),
            0.19634954084936207,
            places=12,
        )

    def test_default_design_has_positive_port_and_finite_response(self):
        result = design(values())
        self.assertGreater(result.net_volume_l, 0)
        self.assertGreater(result.port_diameter_mm, 0)
        self.assertGreater(result.port_length_mm, 0)
        self.assertTrue(math.isfinite(result.f3_hz))
        self.assertTrue(math.isfinite(result.peak_db))
        self.assertEqual(result.target_fb_hz, 35.0)

    def test_air_velocity_warning_is_explicit(self):
        result = design(values(port_diameter_mm=25, xmax_mm=20))
        self.assertGreater(result.port_air_velocity_m_s, 17)
        self.assertTrue(any("porthastighet" in warning for warning in result.warnings))

    def test_too_small_baffle_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "baffeln"):
            design(values(width_mm=100))

    def test_manual_port_must_fit_depth(self):
        with self.assertRaisesRegex(ValueError, "djupet"):
            design(values(depth_mm=70, port_diameter_mm=100))

    def test_auto_port_uses_the_largest_depth_feasible_diameter(self):
        result = design(values())
        self.assertLessEqual(result.port_length_mm, result.depth_available_mm)
        larger = result.port_diameter_mm + 0.1
        larger_length = port_length_m(
            result.net_volume_l / 1000.0,
            result.target_fb_hz,
            larger / 1000.0,
        ) * 1000.0
        self.assertGreater(larger_length, result.depth_available_mm)

    def test_back_clearance_changes_the_available_port_depth(self):
        result = design(values(back_clearance_mm=30))
        self.assertEqual(result.depth_available_mm, 252.0)
        self.assertLess(result.port_diameter_mm, design(values()).port_diameter_mm)

    def test_auto_port_respects_the_baffle_height(self):
        result = design(values(height_mm=300))
        self.assertEqual(result.port_diameter_mm, 42.0)
        required_height = (
            result.port_diameter_mm + 2 * 3 + 15 + 185 + 2 * 8
        )
        self.assertLessEqual(required_height, 300 - 2 * 18)

    def test_negative_tolerance_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "edge_margin_mm"):
            design(values(edge_margin_mm=-1))

    def test_horn_cutoff_and_flare_are_inverses(self):
        flare = horn_flare_constant_per_m(100.0)
        self.assertAlmostEqual(flare, 3.6563734751571713, places=12)
        self.assertAlmostEqual(horn_cutoff_hz(flare), 100.0, places=9)
        self.assertAlmostEqual(horn_mouth_area_m2(100.0), 0.9399586840215401, places=12)
        self.assertAlmostEqual(horn_length_m(100.0, 0.022), 1.0269173795518218, places=9)

    def test_horn_invalid_inputs_return_nan(self):
        for function, args in [
            (horn_flare_constant_per_m, (0.0,)),
            (horn_mouth_area_m2, (float("nan"),)),
            (horn_length_m, (100.0, 0.0)),
            (horn_cutoff_hz, (-1.0,)),
        ]:
            with self.subTest(function=function.__name__, args=args):
                self.assertTrue(math.isnan(function(*args)))

    def test_horn_non_expanding_geometry_has_non_positive_length(self):
        self.assertLess(horn_length_m(500.0, 0.22), 0.0)
        self.assertEqual(horn_length_m(100.0, horn_mouth_area_m2(100.0)), 0.0)

    def test_horn_design_defaults_target_fc_to_fs(self):
        result = horn_design({})
        self.assertEqual(result.fc_hz, 45.0)
        self.assertEqual(result.fs_hz, 45.0)
        self.assertEqual(result.throat_area_m2, 0.022)
        self.assertTrue(any("mynningarean" in warning for warning in result.warnings))
        self.assertTrue(any("hornlängden" in warning for warning in result.warnings))
        self.assertIn("Ingen CAD", result.summary())
        self.assertIn("SPL-/F3-respons", result.summary())

    def test_horn_design_accepts_explicit_fc(self):
        result = horn_design({"fs_hz": 45, "sd_cm2": 220, "target_fc_hz": 100})
        self.assertEqual(result.fc_hz, 100.0)
        self.assertAlmostEqual(result.flare_constant_per_m, 3.6563734751571713)
        self.assertAlmostEqual(result.mouth_area_m2, 0.9399586840215401)
        self.assertAlmostEqual(result.length_m, 1.0269173795518218)
        self.assertEqual(len(result.warnings), 1)
        self.assertIn("hornlängden", result.warnings[0])

    def test_horn_design_rejects_invalid_and_non_expanding_inputs(self):
        for values, message in [
            ({"fs_hz": 0}, "fs_hz"),
            ({"sd_cm2": 0}, "sd_cm2"),
            ({"target_fc_hz": -1}, "target_fc_hz"),
            ({"fs_hz": 100, "sd_cm2": 10000, "target_fc_hz": 100}, "expanderande"),
        ]:
            with self.subTest(values=values):
                with self.assertRaisesRegex(ValueError, message):
                    horn_design(values)


if __name__ == "__main__":
    unittest.main()
