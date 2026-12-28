# InventCraft-adapter

Parametrisk rektangulär basreflexlåda med ett element och en rund port, samt ett
separat hornkommando. Akustiken är ett estimat, inte en fysiskt validerad simulering.

Den rena akustikkärnan ligger i `speaker_cabinet/acoustic_core.py`.
Planner, validering och auto-portpolicy ligger i `acoustics.py`; CAD-steg och
plugin-adapter ligger i `geometry.py` och `plugin.py`.

## Horn, version 2

Kommandot `horn` planerar ett bakladdat exponentialhorn utan CAD. Mål-Fc är
primärt mål och 0 väljer Fs; halsarean sätts till elementets Sd. Mynningarean
använder full-space-baseline. Resultatet innehåller flare, mynningarea, längd
och storleksvarningar, men ingen kabinettplatsbedömning, SPL-/F3-respons eller
fysisk validering. Det befintliga `cabinet`-byggsteget och kommandot `acoustic`
är oförändrade.

## Tester

Från `adapters/inventcraft`:

```sh
python3 -m unittest discover -s tests -v
```

Testerna använder endast Python standardbibliotek. De gemensamma
referensvektorerna läses från `acoustic-core/vectors.json` i repoets rot.
För host-verifiering krävs en InventCraft-installation; den behövs inte för
unit-testerna.
