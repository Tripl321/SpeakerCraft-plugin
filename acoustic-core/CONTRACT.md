# Gemensamt akustikkontrakt, version 1 + horn V2

Detta är ett kontrakt för de rena akustikfunktionerna, inte en gemensam
körbar implementation. InventCraft och SolidCraft använder separata native
implementationer: Python respektive Rust. V1 och horn-V2 inför inte FFI,
WASM-bridge eller ett nytt runtime.

Akustikresultaten är estimat, inte fysiskt validerade simuleringar. Version 1
omfattar basreflex; horn utökas separat i avsnittet om version 2 nedan.
Strukturell vibration ingår inte.

## Ägarskap

- **InventCraft-adaptern** ansvarar för Python-implementation, planner,
  validering, auto-portpolicy, geometri, JSON-schema, feltexter och publicering.
- **SolidCraft-adaptern** ansvarar för Rust-implementation, planner, dialog,
  geometri, JSON-schema, feltexter och publicering.
- Det gemensamma repoet äger kontraktet och golden-vektorerna. Adaptrarna får
  behålla programspecifika beteenden som inte finns i kärnan.
- Sluten låda och `vented_optimal_h` är i den nuvarande piloten Rust-only och
  ingår inte i detta kontrakt.

## Enheter och skalärer

Kärnans vanliga enheter är SI: meter, kubikmeter, hertz, kvadratmeter och m/s.
Den uttryckliga funktionen `driver_displacement_mm3` returnerar mm³.
Följande parametrar är dimensionslösa:

- `alpha = Vas_eff / Vb_net`
- `h = Fb / Fs`
- `y = f / Fs`
- `qts` är elementets totala Q.

Konvertering från mm, liter och cm² hör till adaptern/plannern. Kärnfunktionerna
tar skalära argument, inte cross-language DTO:er.

## Referenskonstanter

```text
c_air = 343.684 m/s
end_correction = 0.732
driver_depth_ratio = 0.2
```

Ljudhastigheten motsvarar 20 °C, 30 % relativ fuktighet och 101 325 Pa.

## Funktioner i version 1

```text
driver_displacement_mm3(cutout_mm)
port_area_m2(diameter_m)
port_area_ratio(diameter_m, count, sd_eff_m2)
port_length_m(vb_m3, fb_hz, diameter_m, count=1)
max_port_diameter_for_depth(depth_m, vb_m3, fb_hz)
vented_mag2(qts, alpha, h, y)
vented_peak_db(qts, alpha, h)
vented_f3_ratio(qts, alpha, h)
```

### Elementvolym och portgeometri

Elementvolymen är en grov uppskattning som en cylinder under hålet:

```text
driver_displacement_mm3(cutout_mm)
  = (pi / 4) * cutout_mm^2 * (0.2 * cutout_mm)

port_area_m2(d) = pi * d^2 / 4
port_area_ratio(d, count, sd_eff) = count * port_area_m2(d) / sd_eff
```

Portlängden för `count` identiska runda rör är

```text
L = c_air^2 * count * A / ((2*pi*Fb)^2 * Vb) - 0.732 * d
A = pi * d^2 / 4
```

**Ändkorrektionen dras av en gång, oberoende av `count`.** Det är den
befintliga OpenISD-beräkningen och ska inte ändras till
`count * 0.732 * d` vid en refactor. En negativ längd betyder att
ändkorrektionen är större än masstermen.

`max_port_diameter_for_depth` returnerar den största diameter vars
portlängd, för ett rör, är lika med tillgängligt djup.

### Förlustfri basreflexmodell

Med `a = 1 + alpha + h^2`, `inv_q2 = 1 / qts^2`, `h2 = h^2` och
`z = y^2` definieras

```text
|H|^2 = z^4 / D(z)

c0 = -2*a + inv_q2
c1 = a^2 + 2*h2*(1 - inv_q2)
c2 = -2*a*h2 + h2^2*inv_q2
c3 = h2^2
D(z) = (((z + c0)*z + c1)*z + c2)*z + c3
```

`vented_peak_db` returnerar största passbandspuckel i dB relativt 0 dB.
`vented_f3_ratio` returnerar lägsta normaliserade frekvens där responsen når
−3 dB, det vill säga `|H|^2 = 0.5`. Referenssökningen börjar vid `y = 0.002`,
går med faktorn `1.01` och söker tills `y < 1000`. Om ingen korsning hittas
returneras `NaN`.

## Giltiga indata och felbeteende

Kontraktet definierar giltiga indata: positiva volymer, frekvenser, diametrar,
djup och `sd_eff_m2`; `count >= 1`; `qts > 0`; `alpha >= 0`; `h >= 0`; och
`y > 0` där parametern används.

Hantering av ogiltiga indata, feltexter och exceptioner sammanfogas inte i
version 1. Auto-portval, bakre klaring, elementantal, effektiv Sd/Vas och
varningar hör till adaptern.

## Golden-vektorer

`vectors.json` är den maskinläsbara källan för gemensamma referensvärden.
Varje vektor anger funktion, namngivna argument, förväntat värde och absolut
tolerans. Vektorerna täcker OpenISD-portlängd, B4-alignment, F3-exempel,
djupinversion, elementvolym, portarea samt horn-V2:s flare, mynningarea,
hornlängd och inversen cutoff/flare.

Portformlerna är porterade från OpenISD (MIT License, Copyright (c) 2026
OpenISD contributors): <https://github.com/Johnlon/openisd>,
`packages/design/engine/vent/VentEngine.ts` och `air.ts`.

## Horn, version 2 (planner-only)

Version 2 lägger till ett bakladdat exponentialhorn som ersätter basreflexporten
i hornläget. Det är en geometrisk baseline för ett rektangulärt kabinett med ett
element, inte en full horn- eller högtalar simulering. Ingen CAD-geometri,
platsbedömning, kopplingskammare, dämpning, SPL-/impedansrespons eller F3 beräknas
i detta steg.

### Funktioner i version 2

```text
horn_flare_constant_per_m(fc_hz)
horn_mouth_area_m2(fc_hz)
horn_length_m(fc_hz, throat_area_m2)
horn_cutoff_hz(flare_constant_per_m)
```

`fc_hz` är målcutoff Fc i hertz. Halsarean `throat_area_m2` sätts av plannern till
elementets effektiva membranarea Sd; kärnan tar arean i m². Flare konstanten returneras
i 1/m, areor i m² och längden i meter. `horn_cutoff_hz` är inversen av flare formeln.

### Konsistent exponentialgeometri och full-space baseline

Med ljudhastigheten `c_air` från referenskonstanterna definieras

```text
m        = 4 * pi * Fc / c_air                         [1/m]
S_mouth  = (c_air / (2 * Fc))^2 / pi                   [m²]
L        = ln(S_mouth / S_throat) / m                  [m]
Fc       = c_air * m / (4 * pi)                        [Hz]
```

Mynningarean använder full-space baseline utan golv- eller hörnreduktion. Det är
inte en användarvalbar radiationslastning i version 2. Samma Fc används för flare
och mynningarea så att geometrin är konsistent enligt källan. Halsarea = Sd är
plannerns baseline; ingen separat halsareaparameter införs.

Modellen är baserad på Martin J. Kings *Horn Physics*, avsnitt 5.1–5.3, och
*Back Horn*, avsnitt 7: <http://www.quarter-wave.com/Horns/Horn_Physics.pdf> och
<http://www.quarter-wave.com/Horns/Back_Horn.pdf>. Källan anger Copyright © 2008
Martin J. King. Formlerna refereras; ingen källkod kopieras.

### Giltiga indata, varningar och gränser

Hornfunktionerna kräver ändliga, positiva `fc_hz`, `throat_area_m2` och
`flare_constant_per_m`. Kärnorna returnerar `NaN` för ogiltiga hornindata i både
Python och Rust. Om `S_mouth <= S_throat` är den beräknade längden noll eller
negativ; plannern ska då avvisa geometrin som ogiltig för ett expanderande horn.
Storleksvarningar får inte tolkas som att hornet får plats i kabinettet. Adapter-
specifika feltexter och validering hålls utanför kärnan, liksom i version 1.

Resultat ska uttryckligen märkas som geometriska akustikestimat. Full SPL/F3-
respons, fysisk validering och CAD/platsbedömning är uttryckliga icke-mål för V2.

InventCraft exponerar detta som kommandot `horn`. SolidCraft exponerar en egen
entry `horn` med `effect: "read"` och `dialog_hook: true`; den anropar inga
hostkommandon och ändrar ingen modell. Båda adaptrarna behåller sina V1-entrier
och CAD-beteenden oförändrade.
