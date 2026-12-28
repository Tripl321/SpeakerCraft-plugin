# Separata native akustikkärnor utan FFI

SpeakerCraft-plugin delar akustikkontrakt och golden-vektorer, men behåller separata Python- och Rust-implementationer i InventCraft- och SolidCraft-adaptrarna. Vi inför inte FFI, WASM-bridge eller nytt runtime i V1 eftersom adaptrarna redan har egna native byggverktyg och detta minimerar integrations- och verifieringsrisken.
