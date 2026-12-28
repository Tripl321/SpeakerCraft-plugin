"""Small, dependency-free Thiele/Small estimates for the InventCraft pilot.

The port equation follows OpenISD's Helmholtz model.  This is an estimate,
not a measured or physically validated loudspeaker simulation.

Pure numerical functions live in ``acoustic_core.py``; this module owns the
InventCraft planner and keeps the existing function imports compatible.
"""
from __future__ import annotations

from dataclasses import dataclass
from math import isfinite, pi
from typing import Mapping

from .acoustic_core import (
    C_AIR,
    DRIVER_DEPTH_RATIO,
    END_CORRECTION,
    driver_displacement_mm3,
    max_port_diameter_for_depth,
    port_area_m2,
    port_area_ratio,
    port_length_m,
    vented_f3_ratio,
    vented_mag2,
    vented_peak_db,
)

MIN_PORT_DIAMETER_MM = 25.0
EDGE_MM = 8.0
GAP_MM = 15.0
BACK_CLEARANCE_MM = 10.0
PORT_WALL_MM = 3.0


@dataclass(frozen=True)
class DesignInput:
    width_mm: float = 240.0
    height_mm: float = 420.0
    depth_mm: float = 300.0
    wall_mm: float = 18.0
    edge_margin_mm: float = EDGE_MM
    hole_gap_mm: float = GAP_MM
    port_wall_mm: float = PORT_WALL_MM
    back_clearance_mm: float = BACK_CLEARANCE_MM
    fs_hz: float = 45.0
    qts: float = 0.42
    vas_l: float = 45.0
    sd_cm2: float = 220.0
    cutout_mm: float = 185.0
    xmax_mm: float = 5.0
    target_fb_hz: float = 35.0
    port_diameter_mm: float = 0.0  # zero selects the automatic diameter
    max_port_velocity_m_s: float = 17.0

    @classmethod
    def from_values(cls, values: Mapping[str, float]) -> "DesignInput":
        defaults = cls()
        names = tuple(defaults.__dataclass_fields__)
        return cls(**{
            name: float(values.get(name, getattr(defaults, name)))
            for name in names
        })


@dataclass
class DesignResult:
    gross_volume_l: float
    net_volume_l: float
    alpha: float
    target_fb_hz: float
    f3_hz: float
    peak_db: float
    port_diameter_mm: float
    port_length_mm: float
    port_area_ratio: float
    port_air_velocity_m_s: float
    depth_available_mm: float
    warnings: list[str]

    def summary(self) -> str:
        text = (
            f"Estimat (inte validerad simulering): mål-Fb {self.target_fb_hz:.1f} Hz, "
            f"F3 {self.f3_hz:.1f} Hz, puckel {self.peak_db:.2f} dB; "
            f"nettovolym {self.net_volume_l:.2f} L. "
            f"Port Ø{self.port_diameter_mm:.1f} mm × {self.port_length_mm:.1f} mm; "
            f"estimerad lufthastighet {self.port_air_velocity_m_s:.1f} m/s."
        )
        if self.warnings:
            text += "\n" + "\n".join(self.warnings)
        return text


def _positive(values: Mapping[str, float], names: tuple[str, ...]) -> None:
    for name in names:
        value = values[name]
        if not isfinite(value) or value <= 0:
            raise ValueError(f"{name} måste vara ett ändligt tal större än 0.")


def _nonnegative(values: Mapping[str, float], names: tuple[str, ...]) -> None:
    for name in names:
        value = values[name]
        if not isfinite(value) or value < 0:
            raise ValueError(f"{name} måste vara ett ändligt tal större än eller lika med 0.")


def _automatic_port_diameter(
    net_volume_l: float,
    target_fb_hz: float,
    inner_width_mm: float,
    inner_height_mm: float,
    depth_available_mm: float,
    wall_mm: float,
    edge_margin_mm: float,
    hole_gap_mm: float,
    port_wall_mm: float,
    cutout_mm: float,
) -> float:
    """Choose the largest round port that satisfies the geometric limits.

    For a fixed cabinet volume and target Fb, a larger diameter means more
    port area and therefore a lower linear air-velocity estimate.  The depth
    equation gives the largest diameter whose calculated length fits; the
    baffle equation gives the other upper bound.  Rounding down keeps the
    depth constraint intact.
    """
    width_max = inner_width_mm - 2.0 * edge_margin_mm - 2.0 * port_wall_mm
    height_max = (
        inner_height_mm - 2.0 * edge_margin_mm - hole_gap_mm
        - cutout_mm - 2.0 * port_wall_mm
    )
    baffle_max = min(width_max, height_max)
    if baffle_max < MIN_PORT_DIAMETER_MM:
        raise ValueError(
            "Baffeln är för liten för en port med kantmarginal och hålavstånd. "
            "Öka lådans mått eller minska elementhålet."
        )

    depth_fit = max_port_diameter_for_depth(
        depth_available_mm / 1000.0, net_volume_l / 1000.0, target_fb_hz
    ) * 1000.0
    diameter = int(min(baffle_max, depth_fit) * 10.0) / 10.0
    if diameter < MIN_PORT_DIAMETER_MM:
        raise ValueError(
            f"Porten får inte plats i djupet: minst Ø{MIN_PORT_DIAMETER_MM:g} mm krävs. "
            "Öka lådans djup eller välj ett högre mål-Fb."
        )

    length_mm = port_length_m(
        net_volume_l / 1000.0, target_fb_hz, diameter / 1000.0
    ) * 1000.0
    if length_mm <= wall_mm or length_mm > depth_available_mm + 1e-6:
        raise ValueError(
            "Ingen rund port med minst "
            f"Ø{MIN_PORT_DIAMETER_MM:g} mm kan ge mål-Fb inom lådans djup och väggtjocklek. "
            "Öka lådans djup eller justera mål-Fb."
        )
    return diameter


def design(values: Mapping[str, float]) -> DesignResult:
    """Validate inputs and calculate one round-port bass-reflex design."""
    item = DesignInput.from_values(values)
    numeric = {name: getattr(item, name) for name in item.__dataclass_fields__}
    _positive(numeric, (
        "width_mm", "height_mm", "depth_mm", "wall_mm", "port_wall_mm",
        "fs_hz", "qts", "vas_l", "sd_cm2", "cutout_mm", "xmax_mm",
        "target_fb_hz", "max_port_velocity_m_s",
    ))
    _nonnegative(numeric, (
        "edge_margin_mm", "hole_gap_mm", "back_clearance_mm",
    ))
    if item.port_diameter_mm < 0 or not isfinite(item.port_diameter_mm):
        raise ValueError("port_diameter_mm måste vara 0 (auto) eller ett positivt tal.")

    inner_width = item.width_mm - 2.0 * item.wall_mm
    inner_height = item.height_mm - 2.0 * item.wall_mm
    inner_depth = item.depth_mm - 2.0 * item.wall_mm
    if min(inner_width, inner_height, inner_depth) <= 0:
        raise ValueError("Godstjockleken är för stor för något av lådmåtten.")

    gross_mm3 = inner_width * inner_height * inner_depth
    displacement_mm3 = driver_displacement_mm3(item.cutout_mm)
    net_mm3 = gross_mm3 - displacement_mm3
    if net_mm3 <= 0:
        raise ValueError("Elementets uppskattade volym är större än lådans innervolym.")
    gross_volume_l = gross_mm3 / 1e6
    net_volume_l = net_mm3 / 1e6
    depth_available_mm = item.depth_mm - item.wall_mm - item.back_clearance_mm
    if depth_available_mm <= 0:
        raise ValueError("Lådan är för grund för porten och bakre klaring.")

    if item.port_diameter_mm == 0:
        port_diameter = _automatic_port_diameter(
            net_volume_l, item.target_fb_hz, inner_width, inner_height,
            depth_available_mm, item.wall_mm, item.edge_margin_mm,
            item.hole_gap_mm, item.port_wall_mm, item.cutout_mm,
        )
    else:
        port_diameter = item.port_diameter_mm
    if port_diameter < MIN_PORT_DIAMETER_MM:
        raise ValueError(f"Portdiametern måste vara minst {MIN_PORT_DIAMETER_MM:g} mm.")

    port_outer_diameter = port_diameter + 2.0 * item.port_wall_mm
    if max(item.cutout_mm, port_outer_diameter) + 2.0 * item.edge_margin_mm > inner_width:
        raise ValueError("Elementhål och port får inte plats på baffelns bredd.")
    required_height = (
        port_outer_diameter + item.hole_gap_mm + item.cutout_mm
        + 2.0 * item.edge_margin_mm
    )
    if required_height > inner_height:
        raise ValueError("Element och port får inte plats staplade på baffelns höjd.")

    port_length_mm = port_length_m(
        net_volume_l / 1000.0, item.target_fb_hz, port_diameter / 1000.0
    ) * 1000.0
    if port_length_mm <= item.wall_mm:
        raise ValueError(
            f"Portlängden blir {port_length_mm:.1f} mm vid mål-Fb "
            f"{item.target_fb_hz:g} Hz – öka portdiametern eller lådans volym."
        )
    if port_length_mm > depth_available_mm + 1e-6:
        raise ValueError(
            f"Porten blir {port_length_mm:.1f} mm lång men får bara plats "
            f"{depth_available_mm:.1f} mm i djupet."
        )

    alpha = item.vas_l / net_volume_l
    h = item.target_fb_hz / item.fs_hz
    f3_ratio = vented_f3_ratio(item.qts, alpha, h)
    if not isfinite(f3_ratio):
        raise ValueError("Akustikmodellen kunde inte beräkna F3 för dessa värden.")
    peak_db = vented_peak_db(item.qts, alpha, h)
    sd_m2 = item.sd_cm2 / 10000.0
    area_m2 = port_area_m2(port_diameter / 1000.0)
    area_ratio = port_area_ratio(port_diameter / 1000.0, 1, sd_m2)
    # Conservative linear-excursion estimate, not a power or thermal model.
    air_velocity = (
        2.0 * pi * item.target_fb_hz * sd_m2 * (item.xmax_mm / 1000.0) / area_m2
    )
    warnings: list[str] = []
    if area_ratio < 0.08:
        warnings.append("Portarean är under 8 % av Sd – risk för blåsljud.")
    if air_velocity > item.max_port_velocity_m_s:
        warnings.append(
            f"Estimerad porthastighet {air_velocity:.1f} m/s överstiger gränsen "
            f"{item.max_port_velocity_m_s:.1f} m/s – öka portarean."
        )

    return DesignResult(
        gross_volume_l=gross_volume_l,
        net_volume_l=net_volume_l,
        alpha=alpha,
        target_fb_hz=item.target_fb_hz,
        f3_hz=item.fs_hz * f3_ratio,
        peak_db=peak_db,
        port_diameter_mm=port_diameter,
        port_length_mm=port_length_mm,
        port_area_ratio=area_ratio,
        port_air_velocity_m_s=air_velocity,
        depth_available_mm=depth_available_mm,
        warnings=warnings,
    )
