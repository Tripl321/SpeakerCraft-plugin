import sys
import types
import unittest
from unittest.mock import patch

from speaker_cabinet import plugin


class FakeField:
    def __init__(self, key, label, kind="number", default=0, tip="", **kwargs):
        self.key = key
        self.label = label
        self.kind = kind
        self.default = default
        self.tip = tip
        self.kwargs = kwargs


class FakeBuilder:
    def __init__(self, **kwargs):
        self.__dict__.update(kwargs)


class FakeCommand:
    def __init__(self, **kwargs):
        self.__dict__.update(kwargs)


class FakeAPI:
    def __init__(self):
        self.builders = []
        self.commands = []

    def add_builder(self, builder):
        self.builders.append(builder)

    def add_command(self, command):
        self.commands.append(command)


class PluginAdapterTests(unittest.TestCase):
    def test_setup_registers_builder_and_command(self):
        api_module = types.ModuleType("inventcraft.plugin_api")
        api_module.NUMBER = "number"
        api_module.CHOICE = "choice"
        api_module.Field = FakeField
        api_module.Builder = FakeBuilder
        api_module.Command = FakeCommand
        package = types.ModuleType("inventcraft")
        package.__path__ = []
        api = FakeAPI()
        with patch.dict(sys.modules, {
            "inventcraft": package,
            "inventcraft.plugin_api": api_module,
        }):
            plugin.setup(api)
        self.assertEqual([item.id for item in api.builders], ["cabinet"])
        self.assertEqual([item.id for item in api.commands], ["acoustic"])
        self.assertGreater(len(api.builders[0].fields), 10)
        keys = {field.key for field in api.builders[0].fields}
        self.assertTrue({
            "edge_margin_mm", "hole_gap_mm", "port_wall_mm", "back_clearance_mm",
        }.issubset(keys))

    def test_calculate_reports_estimate(self):
        api_module = types.ModuleType("inventcraft.plugin_api")
        api_module.NUMBER = "number"
        api_module.CHOICE = "choice"
        api_module.Field = FakeField
        api_module.Builder = FakeBuilder
        api_module.Command = FakeCommand
        package = types.ModuleType("inventcraft")
        package.__path__ = []

        class Context:
            def __init__(self):
                self.messages = []

            def ask(self, title, fields):
                return {field.key: field.default for field in fields}

            def say(self, message):
                self.messages.append(message)

        context = Context()
        with patch.dict(sys.modules, {
            "inventcraft": package,
            "inventcraft.plugin_api": api_module,
        }):
            plugin.calculate(context)
        self.assertEqual(len(context.messages), 1)
        self.assertIn("Estimat", context.messages[0])
        self.assertIn("Port", context.messages[0])


if __name__ == "__main__":
    unittest.main()
