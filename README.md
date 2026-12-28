# SpeakerCraft-plugin

Gemensamt akustikkontrakt och programvaruspecifika adaptrar för högtalarlådor i
InventCraft och SolidCraft.

> **Status:** källkod för båda adaptrarna finns i repot. De gemensamma
> akustikkärnorna har separata Python- och Rust-implementationer och kör samma
> golden-vektorer. Akustikresultaten är estimat, inte fysiskt validerade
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
<https://github.com/Johnlon/openisd>.
