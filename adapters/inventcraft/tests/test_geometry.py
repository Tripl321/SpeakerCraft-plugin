import unittest

from speaker_cabinet.acoustics import DesignInput, design
from speaker_cabinet.geometry import cabinet_steps


def values(**changes):
    item = DesignInput()
    result = {name: getattr(item, name) for name in item.__dataclass_fields__}
    result.update(changes)
    return result


class GeometryTests(unittest.TestCase):
    def test_default_steps_contain_cavity_tube_and_both_holes(self):
        steps = cabinet_steps(values())
        by_name = {step.get("name"): step for step in steps}
        self.assertEqual(by_name["Cabinet outer"]["op"], "primitive")
        self.assertEqual(by_name["Inner cavity"]["operation"], "cut")
        self.assertEqual(by_name["Port tube outer"]["operation"], "join")
        self.assertEqual(by_name["Port bore"]["operation"], "cut")
        self.assertEqual(by_name["Driver cutout"]["operation"], "cut")

    def test_cad_parameters_include_calculated_port(self):
        inputs = values()
        result = design(inputs)
        steps = cabinet_steps(inputs, result)
        parameters = {
            step["name"]: step["value"]
            for step in steps if step["op"] == "parameter"
        }
        self.assertEqual(parameters["W"], inputs["width_mm"])
        self.assertEqual(parameters["PD"], result.port_diameter_mm)
        self.assertEqual(parameters["PL"], result.port_length_mm)
        self.assertIn("PD", parameters["PORT_Z"])
        self.assertIn("CUTOUT", parameters["DRIVER_Z"])

    def test_port_tube_is_bored_through_front_wall(self):
        steps = cabinet_steps(values())
        bore = next(step for step in steps if step.get("name") == "Port bore")
        self.assertEqual(bore["operation"], "cut")
        self.assertEqual(bore["distance"], "PL + 0.2")
        sketch = next(step for step in steps if step.get("id") == "port_bore")
        self.assertEqual(sketch["plane"]["normal"], [0, 1, 0])

    def test_editable_tolerances_reach_cad_parameters(self):
        inputs = values(width_mm=260, edge_margin_mm=12, hole_gap_mm=20, port_wall_mm=4)
        steps = cabinet_steps(inputs)
        parameters = {
            step["name"]: step["value"]
            for step in steps if step["op"] == "parameter"
        }
        self.assertEqual(parameters["EDGE"], 12)
        self.assertEqual(parameters["GAP"], 20)
        self.assertEqual(parameters["PW"], 4)
        self.assertIn("EDGE", parameters["PORT_Z"])
        self.assertIn("GAP", parameters["DRIVER_Z"])


if __name__ == "__main__":
    unittest.main()
