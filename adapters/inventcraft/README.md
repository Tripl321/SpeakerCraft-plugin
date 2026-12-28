# InventCraft-adapter

Parametrisk rektangulär basreflexlåda med ett element och en rund port.
Akustiken är ett estimat, inte en fysiskt validerad simulering.

Den rena akustikkärnan ligger i `speaker_cabinet/acoustic_core.py`.
Planner, validering och auto-portpolicy ligger i `acoustics.py`; CAD-steg och
plugin-adapter ligger i `geometry.py` och `plugin.py`.

## Tester

Från `adapters/inventcraft`:

```sh
python3 -m unittest discover -s tests -v
```

Testerna använder endast Python standardbibliotek. De gemensamma
referensvektorerna läses från `acoustic-core/vectors.json` i repoets rot.
För host-verifiering krävs en InventCraft-installation; den behövs inte för
unit-testerna.
