# The launcher's levers, counted

The tools behind `docs/LAUNCHER_LEVERS_CENSUS.md`: which of the levers the owner's flights set change what the exe draws when left out. Run them again after the launcher or a default changes.

1. `python -I levers.py <Enhanced flight's launch.json> <Classic flight's launch.json> levers.tsv` lists every `MERCS_` name the two flights set, with both values. A flight's `launch.json` is in its run folder under `<flight-runs>\`.
2. `python -I readers.py levers.tsv <repo root> readers.txt` prints where the client reads each one, with the comment above it. Read it for the levers the next step cannot judge.
3. `python -I r2env.py <environment.txt of an R2 census run> levers.tsv r2env.json` writes the R2's own environment (its paths differ from this PC's) and says where it differs from the flight's.
4. `bash r2-loo.sh <exe on the R2> <tag> -Scene <scene>` flies the cockpit self-test on the R2 with every lever, then once more for each lever with that one left out (`loo.ps1`), and copies `hashes.tsv` back. About 25 minutes a scene. It holds the R2's timing lock.
5. `python -I table.py levers.tsv table.md <scene>=<hashes.tsv>...` writes the table. Each lever's kind and note are by hand at the top of that script.

A run whose 16 stills match the base's to the byte shows the exe's default is the launcher's value in that scene. The base is flown twice and must match itself.
