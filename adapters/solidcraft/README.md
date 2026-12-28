# SolidCraft-adapter

SolidCrafts WASM-adapter med sluten låda och basreflex, inklusive dialog,
geometri och host-tester, samt ett separat hornplanerare. Akustikresultaten är
estimat.

Den delade native akustikkärnan ligger i
`speaker-cabinet-src/src/acoustic_core.rs`. `sim.rs` innehåller Rust-only
modeller och re-exporterar kärnan; `lib.rs` innehåller SolidCraft-adaptern.

## Horn, version 2

Entryn `horn` har `effect: "read"` och `dialog_hook: true`. Den beräknar ett
bakladdat exponentialhorn med mål-Fc (0 = Fs), Sd som halsarea och
full-space-baseline för mynningarean. Den anropar inga hostkommandon och ändrar
ingen modell. Storleksvarningar betyder inte att hornet får plats i ett
kabinett; CAD, kabinettplatsbedömning, SPL-/F3-respons och fysisk validering
ingår inte. Entryn `cabinet` och dess CAD-kommandon är oförändrade.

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
