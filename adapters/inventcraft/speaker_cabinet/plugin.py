"""InventCraft adapter for the speaker-cabinet pilot."""
from __future__ import annotations

from .acoustics import design, horn_design
from .geometry import cabinet_steps


def make(values):
    return cabinet_steps(values)


def fields():
    # Import only the stable public API when InventCraft loads the plugin.
    from inventcraft.plugin_api import CHOICE, NUMBER, Builder, Field

    return [
        Field("width_mm", "Bredd", NUMBER, 240, "Ytter bredd", low=60, high=2000),
        Field("height_mm", "Höjd", NUMBER, 420, "Ytter höjd", low=100, high=3000),
        Field("depth_mm", "Djup", NUMBER, 300, "Ytter djup", low=60, high=2000),
        Field("wall_mm", "Vägg", NUMBER, 18, "Godstjocklek för alla väggar", low=6, high=60),
        Field("edge_margin_mm", "Kantmarginal", NUMBER, 8, "Minsta material till baffelns kant", low=0, high=200),
        Field("hole_gap_mm", "Hålavstånd", NUMBER, 15, "Minsta avstånd mellan elementhål och port", low=0, high=500),
        Field("port_wall_mm", "Portväg", NUMBER, 3, "Väggtjocklek på det runda portröret", low=0.5, high=20),
        Field("back_clearance_mm", "Bakre klaring", NUMBER, 10, "Luft mellan portens ände och bakre innervägg", low=0, high=200),
        Field("fs_hz", "Fs", NUMBER, 45, "Elementets resonansfrekvens", unit="Hz", low=5, high=500),
        Field("qts", "Qts", NUMBER, 0.42, "Totalt Q för elementet", unit="", low=0.1, high=1.5),
        Field("vas_l", "Vas", NUMBER, 45, "Ekvivalent volym", unit="L", low=0.5, high=1000),
        Field("sd_cm2", "Sd", NUMBER, 220, "Membranarea", unit="cm²", low=5, high=2200),
        Field("cutout_mm", "Elementhål", NUMBER, 185, "Håldiameter i baffeln", low=20, high=1000),
        Field("xmax_mm", "Xmax", NUMBER, 5, "Enkelvägs slaglängd för hastighetsestimat", unit="mm", low=0.1, high=100),
        Field("target_fb_hz", "Mål-Fb", NUMBER, 35, "Avstämning för Helmholtz-estimatet", unit="Hz", low=20, high=150),
        Field("port_diameter_mm", "Portdiameter", NUMBER, 0, "0 = automatisk; annars innerdiameter", low=0, high=1000),
        Field("max_port_velocity_m_s", "Hastighetsgräns", NUMBER, 17, "Varning över denna estimerade hastighet", unit="m/s", low=1, high=100),
    ]


def horn_fields():
    # Import only the stable public API when InventCraft loads the plugin.
    from inventcraft.plugin_api import NUMBER, Field

    return [
        Field("fs_hz", "Fs", NUMBER, 45, "Elementets resonansfrekvens", unit="Hz", low=5, high=500),
        Field("sd_cm2", "Sd", NUMBER, 220, "Membranarea; hornhalsan sätts till Sd", unit="cm²", low=5, high=2200),
        Field("target_fc_hz", "Mål-Fc", NUMBER, 0, "0 = använd Fs; målcutoff för exponentialhornet", unit="Hz", low=0, high=500),
    ]


def calculate_horn(ctx):
    values = ctx.ask("Bakladdat exponentialhorn – geometriskt estimat", horn_fields())
    if values is None:
        return
    try:
        result = horn_design(values)
    except ValueError as exc:
        ctx.say(str(exc))
        return
    ctx.say(result.summary())


def calculate(ctx):
    values = ctx.ask("Högtalarlåda – akustikestimat", fields())
    if values is None:
        return
    try:
        result = design(values)
    except ValueError as exc:
        ctx.say(str(exc))
        return
    ctx.say(result.summary())


def setup(api):
    from inventcraft.plugin_api import Builder, Command

    api.add_builder(Builder(
        id="cabinet",
        title="Högtalarlåda",
        make=make,
        fields=fields(),
        description=(
            "Bygger en ihålig rektangulär låda med elementhål och rund reflexkanal. "
            "Akustiken är ett estimat, inte en validerad simulering."
        ),
        icon="box",
        tab="Woodwork",
        panel="Akustik",
    ))
    api.add_command(Command(
        id="acoustic",
        title="Beräkna akustik",
        run=calculate,
        description="Visar mål-Fb, F3, portlängd och lufthastighetsvarning som estimat.",
        icon="settings",
        tab="Woodwork",
        panel="Akustik",
    ))
    api.add_command(Command(
        id="horn",
        title="Beräkna horn (ingen CAD)",
        run=calculate_horn,
        description=(
            "Planerar ett bakladdat exponentialhorn med Fc, Sd och full-space-baseline. "
            "Ingen CAD, kabinettplatsbedömning eller SPL-/F3-respons."
        ),
        icon="settings",
        tab="Woodwork",
        panel="Akustik",
    ))
