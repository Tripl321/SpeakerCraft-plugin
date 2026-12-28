# SpeakerCraft-plugin

Gemensamt akustikkontrakt och programvaruspecifika adaptrar för högtalarlådor i InventCraft och SolidCraft.

## Language

**Akustikkärna**:
Rena numeriska akustikfunktioner som delas via kontrakt och golden-vektorer mellan Python och Rust.
_Avoid_: Fysiskt validerad simulering

**Adapter**:
Programspecifik planner, validering, geometri/CAD och publicering för InventCraft eller SolidCraft.
_Avoid_: Gemensam runtime

**Mål-Fb**:
Önskad basreflexavstämning i Hz, använd som primärt designmål.
_Avoid_: Beräknad F3

**Auto-port**:
Adapterpolicy som väljer portdiameter när användaren anger 0; InventCraft och SolidCraft kan ha olika policyer.
_Avoid_: Manuell port

**Mål-Fc**:
Primärt mål för horn-V2 i Hz; värdet 0 väljer elementets Fs. Halsarean är elementets Sd och mynningarean använder full-space-baseline.
_Avoid_: Full SPL-/F3-respons

**Hornplanner**:
Separat planner-only läge för ett bakladdat exponentialhorn i InventCraft och SolidCraft. Ger geometriska mått och storleksvarningar utan CAD eller kabinettplatsbedömning.
_Avoid_: Platsbedömning eller fysisk validering

**Akustikestimat**:
Resultat från den förlustfria Thiele/Small- och Helmholtz-modellen, inte en fysiskt validerad simulering.
_Avoid_: Validerad simulering

**Golden-vektor**:
Ett maskinläsbart referensvärde med indata och tolerans som båda native implementationer måste passera.
_Avoid_: Adapterspecifikt enhetstest
