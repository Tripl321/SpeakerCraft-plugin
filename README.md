# SpeakerCraft-plugin

Gemensamt akustikkontrakt och programvaruspecifika adaptrar för högtalarlådor i
InventCraft och SolidCraft.

> **Status:** källkod för båda adaptrarna finns i repot. De gemensamma
> akustikkärnorna har separata Python- och Rust-implementationer och kör samma
> golden-vektorer. Version 1 omfattar basreflex och version 2 lägger till en
> hornplanerare utan CAD. Akustikresultaten är estimat, inte fysiskt validerade
> simuleringar.

## Struktur

```text
SpeakerCraft-plugin/
  acoustic-core/
    CONTRACT.md       # Funktioner, enheter, formler och avgränsningar
    vectors.json      # Maskinläsbara golden-vektorer med toleranser
  adapters/
    inventcraft/
      speaker_cabinet/ # Python-kärna, planner och InventCraft-adapter
      tests/           # Unit- och gemensamma vektortester
      pyproject.toml
    solidcraft/
      speaker-cabinet-src/ # Rust-kärna, adapter och WIT
      speaker-cabinet/     # Manifest och SolidCraft host-tester
      build.sh
```

Version 1 omfattar den gemensamma akustikkärnan för basreflexlådor. Adaptrarna
behåller sina egna byggverktyg, CAD-integration, validering och publicering.
Inget FFI, WASM-bridge eller nytt runtime införs.

Version 2 lägger till ett bakladdat exponentialhorn i båda adaptrarna som en
planner-only baseline. Mål-Fc är primärt mål (0 väljer Fs), Sd blir halsarea och
mynningarean använder full-space-baseline. InventCrafts `horn`-kommando och
SolidCrafts read-only entry `horn` returnerar geometriska mått och
storleksvarningar utan CAD eller kabinettplatsbedömning. Full SPL-/F3-respons
och fysisk validering ingår inte.

## Tester

```sh
cd adapters/inventcraft
python3 -m unittest discover -s tests -v

cd ../solidcraft
cargo test --manifest-path speaker-cabinet-src/Cargo.toml
```

Båda implementationerna läser samma `acoustic-core/vectors.json`. För
SolidCrafts bygge krävs dessutom Rusts WASM-target och `wasm-tools`; se
`adapters/solidcraft/README.md`.

## Licens

MIT – se [LICENSE](LICENSE). Portformlerna är baserade på OpenISD (MIT License,
Copyright (c) 2026 OpenISD contributors):
<https://github.com/Johnlon/openisd>. Hornformlerna refererar Martin J. Kings
*Horn Physics* och *Back Horn*; källorna och avgränsningarna finns i
`acoustic-core/CONTRACT.md`.
