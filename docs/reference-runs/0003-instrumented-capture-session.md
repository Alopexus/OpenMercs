# Reference run 0003 - Instrumented measurements

The Classic conformance tests classify every row in these two tables. This extract preserves the published measurements. Session setup, captures and working notes are omitted.

## Measurements


### Confirmed

| Prediction | Predicted | Measured | Verdict |
| --- | ---: | ---: | --- |
| `mission_seconds == adjusted_ticks / 181` | exact, every record | exact or one frame behind on **all** records of all five captures | **confirmed** |
| Module base stable across launches | — | `0x011F0000`, eight launches | **confirmed** |
| Jump fuel, full to empty | 9.944 s | 10 s by video | **confirmed**, +0.6% |
| Boost recovery tracks `sum(delta // 4)` | ratio 1.0 | 0.988 DirectDraw, 0.989 Glide | **confirmed** |
| Recovery is frame-rate dependent | — | 3.9% → 61.3% of nominal, renderer change alone | **confirmed** |
| `+0x54` is the held phase | 18-tick steps | **18.0**, **18.0** | **confirmed** |
| Cycle = `+0x54 + +0x58` | 132 / 150 / 168 | 134 / 152 / 170, common-mode +2 | **confirmed** |
| Dissipation = `base_cooling × 100 / 2^17` | — | exact, four distinct chassis | **confirmed** |
| Cooling is environment-dependent | — | bit-identical across two planets | **refuted** |
| Shutdown is a fixed tick gate | interval constant | interval ±7%, peak heat ±148% | **confirmed** |
| Landing damage below threshold | exactly 0 | 0.000 at −15.77 | **confirmed** |
| Landing damage slope | see table | within 0.15 on four landings | **confirmed** |
| Landing damage, legs equal | identical | asymmetry `0.0000` every event | **confirmed** |
| Gravity, 0.8 planet | `0.02367964` | `0.02367973` | **confirmed**, 1.0000 |
| Gravity, 1.1 planet | `0.03255973` | `0.03255971` | **confirmed**, 1.0000 |
| Gravity override inactive | authored set | all values in the authored set | **confirmed** |

### Open

| Prediction | Predicted | Measured | Status |
| --- | ---: | ---: | --- |
| Shutdown gate constant | 1,086 ticks | 1,017–1,086, mean 1,051 | **open** — systematic, and the two slow repeats agree to one tick. Needs the decompiler, not another capture. |
| Landing damage on the insertion drop | 8.46 per leg | **0.000** | **open** — one observation; suppression during mission-start insertion is the leading reading |
| `cMGun`, `cSPLAS` cycles | 22, 29 | modal 26, 30 | **open** — cycles too close to the frame delta at this frame rate |
