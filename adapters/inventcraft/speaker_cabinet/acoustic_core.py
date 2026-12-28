"""Dependency-free acoustic kernel shared by contract with SolidCraft.

The port equation follows OpenISD's Helmholtz model. This is an estimate,
not a measured or physically validated loudspeaker simulation.

This module contains pure numerical functions only. Cabinet packaging,
validation policy, automatic-port selection, and CAD adaptation remain in
``acoustics.py`` and the InventCraft adapter. See ``acoustic-core/CONTRACT.md``
and ``acoustic-core/vectors.json`` in the repository root for the cross-language
contract and golden vectors.
"""
from __future__ import annotations

from math import isfinite, log, log10, pi, sqrt

C_AIR = 343.684  # m/s, 20 °C / 30 % RH / 101 325 Pa
END_CORRECTION = 0.732  # times diameter, per open port end
DRIVER_DEPTH_RATIO = 0.2


def driver_displacement_mm3(cutout_mm: float) -> float:
    """Rough driver displacement: a cylinder below the cutout."""
    return pi / 4.0 * cutout_mm**2 * (DRIVER_DEPTH_RATIO * cutout_mm)


def port_area_m2(diameter_m: float) -> float:
    return pi / 4.0 * diameter_m**2


def port_area_ratio(diameter_m: float, count: int, sd_eff_m2: float) -> float:
    """Port area relative to the effective driver diaphragm area."""
    return count * port_area_m2(diameter_m) / sd_eff_m2


def port_length_m(vb_m3: float, fb_hz: float, diameter_m: float, count: int = 1) -> float:
    """Physical round-port length in metres; negative means too little area.

    The area is multiplied by ``count``. The OpenISD end correction is
    deliberately subtracted once, independently of ``count``; do not change
    that behavior while refactoring the kernel.
    """
    if vb_m3 <= 0 or fb_hz <= 0 or diameter_m <= 0 or count < 1:
        raise ValueError("Portberäkningen kräver positiva volym-, frekvens- och måttvärden.")
    area = count * port_area_m2(diameter_m)
    omega = 2.0 * pi * fb_hz
    return C_AIR**2 * area / (omega**2 * vb_m3) - END_CORRECTION * diameter_m


def max_port_diameter_for_depth(depth_m: float, vb_m3: float, fb_hz: float) -> float:
    """Largest diameter whose calculated length equals the available depth."""
    if depth_m <= 0 or vb_m3 <= 0 or fb_hz <= 0:
        raise ValueError("Djup, volym och Fb måste vara positiva.")
    omega = 2.0 * pi * fb_hz
    k = C_AIR**2 * pi / (4.0 * omega**2 * vb_m3)
    return (END_CORRECTION + sqrt(END_CORRECTION**2 + 4.0 * k * depth_m)) / (2.0 * k)


def horn_flare_constant_per_m(fc_hz: float) -> float:
    """Exponential-horn flare constant for a target cutoff frequency."""
    if not isfinite(fc_hz) or fc_hz <= 0:
        return float("nan")
    return 4.0 * pi * fc_hz / C_AIR


def horn_mouth_area_m2(fc_hz: float) -> float:
    """Full-space minimum mouth area for the target cutoff frequency."""
    if not isfinite(fc_hz) or fc_hz <= 0:
        return float("nan")
    return (C_AIR / (2.0 * fc_hz)) ** 2 / pi


def horn_length_m(fc_hz: float, throat_area_m2: float) -> float:
    """Length of a consistent exponential horn; non-positive means no flare."""
    if (
        not isfinite(fc_hz)
        or not isfinite(throat_area_m2)
        or fc_hz <= 0
        or throat_area_m2 <= 0
    ):
        return float("nan")
    mouth_area = horn_mouth_area_m2(fc_hz)
    flare = horn_flare_constant_per_m(fc_hz)
    return log(mouth_area / throat_area_m2) / flare


def horn_cutoff_hz(flare_constant_per_m: float) -> float:
    """Inverse of :func:`horn_flare_constant_per_m`."""
    if not isfinite(flare_constant_per_m) or flare_constant_per_m <= 0:
        return float("nan")
    return C_AIR * flare_constant_per_m / (4.0 * pi)


def _den_coeffs(qts: float, alpha: float, h: float) -> tuple[float, float, float, float]:
    a = 1.0 + alpha + h * h
    inv_q2 = 1.0 / (qts * qts)
    h2 = h * h
    return (
        -2.0 * a + inv_q2,
        a * a + 2.0 * h2 * (1.0 - inv_q2),
        -2.0 * a * h2 + h2 * h2 * inv_q2,
        h2 * h2,
    )


def _den(coefficients: tuple[float, float, float, float], z: float) -> float:
    c0, c1, c2, c3 = coefficients
    return (((z + c0) * z + c1) * z + c2) * z + c3


def vented_mag2(qts: float, alpha: float, h: float, y: float) -> float:
    """|H|² at normalized frequency y=f/Fs for a lossless vented model."""
    if qts <= 0 or alpha < 0 or h < 0 or y <= 0:
        raise ValueError("Ogiltiga akustikparametrar.")
    z = y * y
    return z**4 / _den(_den_coeffs(qts, alpha, h), z)


def _positive_quadratic_roots(a: float, b: float, c: float) -> list[float]:
    scale = max(abs(a), abs(b), abs(c))
    if scale == 0:
        return []
    if abs(a) <= 1e-13 * scale:
        if abs(b) <= 1e-13 * scale:
            return []
        z = -c / b
        return [z] if z > 0 else []
    discriminant = b * b - 4.0 * a * c
    if discriminant < 0:
        return []
    root = sqrt(discriminant)
    result: list[float] = []
    for z in ((-b - root) / (2.0 * a), (-b + root) / (2.0 * a)):
        if z > 0 and all(abs(z - old) > 1e-9 * max(abs(z), abs(old)) for old in result):
            result.append(z)
    return result


def _positive_cubic_roots(a: float, b: float, c: float, d: float) -> list[float]:
    """Positive roots of a*z³+b*z²+c*z+d, using monotone intervals."""
    scale = max(abs(a), abs(b), abs(c), abs(d))
    if scale == 0:
        return []
    if abs(a) <= 1e-13 * scale:
        return _positive_quadratic_roots(b, c, d)

    def polynomial(z: float) -> float:
        return ((a * z + b) * z + c) * z + d

    cuts = [0.0]
    discriminant = 4.0 * b * b - 12.0 * a * c
    if discriminant > 0:
        root = sqrt(discriminant)
        for z in ((-2.0 * b - root) / (6.0 * a), (-2.0 * b + root) / (6.0 * a)):
            if z > 0:
                cuts.append(z)
    cuts.sort()
    cuts.append(1.0 + max(abs(b), abs(c), abs(d)) / abs(a))
    roots: list[float] = []
    for low, high in zip(cuts, cuts[1:]):
        if high <= low:
            continue
        f_low, f_high = polynomial(low), polynomial(high)
        if f_low == 0:
            if low > 0:
                roots.append(low)
            continue
        if (f_low < 0) == (f_high < 0):
            continue
        left, right = low, high
        f_left = f_low
        for _ in range(80):
            middle = (left + right) / 2.0
            f_middle = polynomial(middle)
            if (f_left < 0) == (f_middle < 0):
                left, f_left = middle, f_middle
            else:
                right = middle
        roots.append((left + right) / 2.0)
    return roots


def vented_peak_db(qts: float, alpha: float, h: float) -> float:
    """Largest passband peak in dB relative to the 0 dB passband."""
    coefficients = _den_coeffs(qts, alpha, h)
    c0, c1, c2, c3 = coefficients
    peak = 1.0
    for z in _positive_cubic_roots(c0, 2.0 * c1, 3.0 * c2, 4.0 * c3):
        denominator = _den(coefficients, z)
        if denominator > 0:
            peak = max(peak, z**4 / denominator)
    return 10.0 * log10(peak)


def vented_f3_ratio(qts: float, alpha: float, h: float) -> float:
    """Lowest normalized frequency where the vented response reaches -3 dB.

    ``NaN`` means that no crossing was found in the search interval.
    """
    y = 0.002
    while y < 1000.0:
        following = y * 1.01
        if vented_mag2(qts, alpha, h, following) >= 0.5:
            low, high = y, following
            for _ in range(80):
                middle = (low + high) / 2.0
                if vented_mag2(qts, alpha, h, middle) < 0.5:
                    low = middle
                else:
                    high = middle
            return (low + high) / 2.0
        y = following
    return float("nan")
