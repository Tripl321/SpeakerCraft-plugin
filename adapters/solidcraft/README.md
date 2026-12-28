# SolidCraft-adapter

SolidCrafts befintliga WASM-adapter med sluten låda och basreflex, inklusive
dialog, geometri och host-tester. Akustikresultaten är estimat.

Den delade native akustikkärnan ligger i
`speaker-cabinet-src/src/acoustic_core.rs`. `sim.rs` innehåller Rust-only
modeller och re-exporterar kärnan; `lib.rs` innehåller SolidCraft-adaptern.

## Tester

Från `adapters/solidcraft`:

```sh
cargo test --manifest-path speaker-cabinet-src/Cargo.toml
```

De gemensamma referensvektorerna läses från `acoustic-core/vectors.json` i
repoets rot vid kompileringen av testerna.

## Bygga och host-testa

Kräver Rust med `wasm32-unknown-unknown` samt `wasm-tools`. Sätt
`WASM_TOOLS` till verktygets sökväg om det inte ligger på `PATH`:

```sh
WASM_TOOLS=/sökväg/till/wasm-tools ./build.sh
```

Bygget skriver `speaker-cabinet/speaker-cabinet.wasm`, som är ignorerat av Git.
Använd SolidCrafts CLI för `plugin check` och `plugin test` på
`speaker-cabinet`-katalogen.
