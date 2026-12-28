"""InventCraft build steps for the pilot cabinet.

The result is an ordinary editable part: an outer box, an inner cavity,
a joined round port tube and two holes through the front baffle.
"""
from __future__ import annotations

from typing import Mapping

from .acoustics import DesignInput, DesignResult, design


def _parameter(name: str, value: object, comment: str) -> dict:
    return {"op": "parameter", "name": name, "value": value, "comment": comment}


def _circle_feature(
    tag: str,
    name: str,
    x: str,
    y: float,
    z: str,
    diameter: str,
    distance: str,
    operation: str,
) -> list[dict]:
    """A circle on an XZ plane, extruded along +Y."""
    return [
        {
            "op": "sketch",
            "id": tag,
            "name": name + " layout",
            "plane": {
                "origin": [x, y, z],
                "normal": [0, 1, 0],
                "x": [1, 0, 0],
            },
            "entities": [{"circle": {"center": [0, 0], "d": diameter}}],
        },
        {
            "op": "extrude",
            "name": name,
            "sketch": "$" + tag,
            "profiles": "outer",
            "distance": distance,
            "operation": operation,
        },
    ]


def cabinet_steps(values: Mapping[str, float], result: DesignResult | None = None) -> list[dict]:
    """Return native InventCraft steps, with driving CAD parameters.

    X is across the front, Y goes into the cabinet and Z is up.  The
    port length is measured from the front exterior; the tube overlaps
    the front wall so it becomes one solid with the cabinet.
    """
    calculated = result if result is not None else design(values)
    item = values
    settings = DesignInput.from_values(values)
    steps = [
        _parameter("W", item["width_mm"], "outside width"),
        _parameter("H", item["height_mm"], "outside height"),
        _parameter("D", item["depth_mm"], "outside depth"),
        _parameter("T", item["wall_mm"], "wall thickness"),
        _parameter("EDGE", settings.edge_margin_mm, "baffle edge margin"),
        _parameter("GAP", settings.hole_gap_mm, "gap between driver and port"),
        _parameter("CUTOUT", item["cutout_mm"], "driver cutout diameter"),
        _parameter("PD", calculated.port_diameter_mm, "port inner diameter"),
        _parameter("PW", settings.port_wall_mm, "port tube wall"),
        _parameter("PL", calculated.port_length_mm, "port length from front exterior"),
        _parameter(
            "PORT_Z",
            "T + EDGE + (PD + 2*PW) / 2",
            "port centre height",
        ),
        _parameter(
            "DRIVER_Z",
            "T + EDGE + PD + 2*PW + GAP + CUTOUT / 2",
            "driver centre height",
        ),
        {
            "op": "primitive",
            "kind": "box",
            "name": "Cabinet outer",
            "body_name": "Cabinet",
            "a": "W",
            "b": "D",
            "c": "H",
            "origin": [0, 0, 0],
        },
        {
            "op": "primitive",
            "kind": "box",
            "name": "Inner cavity",
            "a": "W - 2*T",
            "b": "D - 2*T",
            "c": "H - 2*T",
            "origin": ["T", "T", "T"],
            "operation": "cut",
        },
    ]
    # Join the outside of the tube first, then bore it and the front wall.
    steps.extend(_circle_feature(
        "port_outer", "Port tube outer", "W / 2", 0, "PORT_Z",
        "PD + 2*PW", "PL", "join",
    ))
    steps.extend(_circle_feature(
        "port_bore", "Port bore", "W / 2", -0.1, "PORT_Z",
        "PD", "PL + 0.2", "cut",
    ))
    steps.extend(_circle_feature(
        "driver_bore", "Driver cutout", "W / 2", -0.1, "DRIVER_Z",
        "CUTOUT", "T + 0.2", "cut",
    ))
    steps.append({"op": "properties", "appearance": "#b08d57"})
    return steps
