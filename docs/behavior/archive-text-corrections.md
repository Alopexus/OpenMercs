# Archive text: decoding and the reviewed corrections

Written 2026-12-16 for tester feedback item 18, against the Titanium `MW2.PRJ`. The archive is
never edited: its bytes, checksums, resource names and everything the campaign decides on are
read as written. What follows changes only what a screen shows.

## Where archive prose reaches a screen

| Text | Resource and chunk | Reader | Decoded as | Shown by |
| --- | --- | --- | --- | --- |
| Contract offer and news | definition `CTNT`, `NEWS` | `progression::contract_from_definition` | Windows-1252 (`authored::decode`) | board, contract detail, MercNet, dispatch headline, saved dispatch |
| Briefing orders and journal | `*BRF*` `ORDR` | `Archive::briefing_orders` | Windows-1252 | briefing, co-op guest briefing |
| Debrief report and news | `*DBFS`, `*DBFF` `ORDR` | `Archive::briefing_orders` | Windows-1252 | debrief |
| Hiring profile, personnel record | `PILOT*`, `AEROTEC*` personnel record | `Archive::person` | **was UTF-8, lossy; now Windows-1252** | roster, hiring hall, touch bay |
| Mission objectives | scene `MTBL` record | `mercs_formats::mtbl` | ASCII in every shipped record | HUD objectives, debrief table and lines |
| Generated briefing | built here from the shell catalogue's names | `random_contract::generate_with` | Rust strings | board, briefing, dispatch |

A census of every byte above ASCII inside words across the `BWD` and `MEK` groups found one
value, `0x92` (the apostrophe), in 55 places: definitions' news, briefings, debriefs and 14
places in personnel descriptions. With the `0x91` opening quote, the personnel records hold 23
such marks in 17 biographies, and each was shown as U+FFFD. `PILOT32`, Christian Fulton, now
reads "Christian’s combat experience is limited to a single battle for House Liao."

A biography already saved in a career with its marks lost is mended on load from the archive,
only where the record names its resource and the archive's field is the saved text with the
marks restored (`authored::mend_lossy`). A question mark is never touched.

All six embedded faces (Barlow, Barlow Condensed and IBM Plex Mono, two weights each) carry the
code page's punctuation and Latin-1 accents, so no display fallback is needed
(`ui::tests::every_face_draws_windows_1252_punctuation_and_accents`). The roster's search folds
typographic marks to typed ones on both sides, so `christian's` finds `Christian’s`.

## The corrections

`mercs_formats::proofread` holds one row a resource, field and exact text, replaced as a whole
word only. Another edition's or an add-on's text matches no row. Corrected text matches no row,
so a second pass changes nothing. 103 of the archive's 3,842 texts are changed.

| Written | Shown as | Why | Where (occurrences) |
| --- | --- | --- | --- |
| `Countract` | `Contract` | spelling | BET4CAM1 body, BET5CAM1 body, BETYCAM1 body, BETZCAM1 body, IVA4CAM1 body, IVA5CAM1 body, LUT5CAM1 body, LUT6CAM1 body, MCC5CAM1 body, MCC6CAM1 body, MCC7CAM1 body, NOVICE18 body, OUT4CAM1 body, SOL4CAM1 body, SOL5CAM1 body, SOL6CAM1 body, WOL4CAM1 body, WOL5CAM1 body |
| `canidate` | `candidate` | spelling | FRONCAM1 body, NOVICE1 body, NOVICE30 body, OUT1CAM1 body, SAHACAM1 body, WAT1CAM1 body |
| `activly` | `actively` | spelling | MAS8CAM1 body, MASGCAM1 body |
| `aggresive` | `aggressive` | spelling | PILOT10 biography, PILOT23 biography |
| `Aggresive` | `Aggressive` | spelling | PILOT3 biography |
| `asign` | `assign` | spelling | LETTER orders |
| `chuncks` | `chunks` | spelling | NOVICE15 body, STARCAM1 body |
| `handfull` | `handful` | spelling | RANCCAM1 news |
| `imfamous` | `infamous` | spelling | NOVICE24 body, SIG1CAM1 body |
| `immeditate` | `immediate` | spelling | MAS6CAM1 body |
| `impresive` | `impressive` | spelling | PILOT6 biography |
| `influencial` | `influential` | spelling | MASBCAM1 body |
| `inherrited` | `inherited` | spelling | AEROTEC6 biography |
| `inlcuded` | `included` | spelling | AEROTEC4 biography |
| `media-liasons` | `media-liaisons` | spelling | RAN8CAM1 news, RAN9CAM1 news |
| `monhts` | `months` | spelling | MAS1CAM1 body |
| `opperate` | `operate` | spelling | PILOT20 biography |
| `opperating` | `operating` | spelling | AEROTEC3 biography |
| `opperations` | `operations` | spelling | BET1CAM1 news, BETVCAM1 news, DEMO news, NOVICE12 body, NOVICE2 body ×2, NOVICE3 body ×2, NOVICE4 body ×2, NOVICE8 body ×2, PILOT11 biography, TRA2CAM1 body ×2, TRA3CAM1 body ×2, TRA4CAM1 body ×2, TRAXCAM1 body ×2, TRAYCAM1 body ×2, TRAZCAM1 body ×2 |
| `oppposed` | `opposed` | spelling | NOVICE4 news |
| `origonally` | `originally` | spelling | MCC4CAM1 news, RAN6CAM1 news |
| `Origionally` | `Originally` | spelling | PILOT29 biography |
| `perfers` | `prefers` | spelling | PILOT17 biography |
| `plent` | `plenty` | a dropped letter | PILOT21 biography |
| `preriphery` | `periphery` | spelling | MASBCAM1 body |
| `promisses` | `promises` | spelling | LUT1CAM1 body, NOVICE33 body |
| `recieve` | `receive` | spelling | NOVICE24 body, SIG1CAM1 body |
| `recomended` | `recommended` | spelling | NOVICE12 body |
| `Recomended` | `Recommended` | spelling | NOVICE2 body, NOVICE3 body, NOVICE4 body, NOVICE8 body, TRA2CAM1 body, TRA3CAM1 body, TRA4CAM1 body, TRAXCAM1 body, TRAYCAM1 body, TRAZCAM1 body |
| `safetly` | `safely` | spelling | MCC1SCN1 objective.0.10 |
| `sellingtheir` | `selling their` | a missing space | NOVICE14 news |
| `sensative` | `sensitive` | spelling | FRONCAM1 body, NOVICE30 body, OUT1CAM1 body |
| `supresion` | `suppression` | spelling | MIRACAM1 body |
| `supression` | `suppression` | spelling | MIRACAM1 body |
| `upredictable` | `unpredictable` | spelling | PILOT25 biography |
| `veteren` | `veteran` | spelling | AEROTEC5 biography |
| `equiped` | `equipped` | spelling | MAS3CAM1 body |
| `prefered` | `preferred` | spelling | GRA5DBFS orders |
| `preform` | `perform` | the wrong word | MAS3CAM1 body, MASACAM1 body, NOVICE12 body |
| `preforming` | `performing` | the wrong word | PILOT26 biography |
| `cruel and viscous despot` | `cruel and vicious despot` | the wrong word | RANMCAM1 news, RANNCAM1 news, SOL5CAM1 news |
| `keep you're 'Mech` | `keep your 'Mech` | the wrong word | LETTER orders |
| `through-out` | `throughout` | spelling | MAS7CAM1 news, MASBCAM1 body, RANSCAM1 news, TRA1CAM1 body, TRAWCAM1 body |
| `Armamaents` | `Armaments` | spelling | NOVICE7 news |
| `Comine` | `Combine` | spelling | LUT1CAM1 body, NOVICE33 body |
| `Dargoons` | `Dragoons` | spelling | PILOT3 biography |
| `Dracons Combine` | `Draconis Combine` | spelling | MASGCAM1 news, NOVICE29 news, RANTCAM1 news |
| `Rasalhauge` | `Rasalhague` | spelling | RANPCAM1 news, RANRCAM1 news |
| `Repbulic` | `Republic` | spelling | NOVICE15 body, PILOT25 biography, PILOT29 biography, STARCAM1 body |
| `Simga` | `Sigma` | spelling | IVA5SCN1 objective.0.6 |
| `Tharkaad` | `Tharkad` | the archive's own spelling elsewhere (14 times) | MAS1CAM1 news, RAN4CAM1 news |
| `Theadore` | `Theodore` | Theodore Kurita | MAS1CAM1 news, RAN4CAM1 news |
| `Amphigian` | `Amphigean` | the archive's own spelling elsewhere (19 times) | MAS1CAM1 news, RAN4CAM1 news |
| `Eradani` | `Eridani` | the Eridani Light Horse, as PILOT3 writes it | PILOT1 biography |
| `Hendrick` | `Hendrik` | the archive's own spelling elsewhere (25 times) | NOVICE20 news, RANMCAM1 news, RANNCAM1 news, RANPCAM1 news, RANRCAM1 news, SOL5CAM1 news |
| `FireStalion` | `FireStallion` | the ship's name as SIG3BRF1 writes it | SIG4BRF1 orders |
| `Liezens'` | `Liezen's` | the possessive of Liezen | NOVICE14 news |
| `an small` | `a small` | the article | BET4CAM1 body, BET5CAM1 body, BETYCAM1 body, BETZCAM1 body, IVA4CAM1 body, IVA5CAM1 body, LUT5CAM1 body, LUT6CAM1 body, MCC5CAM1 body, MCC6CAM1 body, MCC7CAM1 body, NOVICE18 body, OUT4CAM1 body, SIG4CAM1 body, SOL4CAM1 body, SOL5CAM1 body, SOL6CAM1 body, WOL4CAM1 body, WOL5CAM1 body |
| `an narrow` | `a narrow` | the article | PILOT5 biography |
| `1.000,000` | `1,000,000` | a figure's separator | MASECAM1 body |
| `\t\t500,00` | `\t\t500,000` | a figure's missing digit: the mission pays 500,000, as GRA2BRF1 writes the same pay (the owner's decision, 2026-12-19). Anchored on the tabs before it, which the whole-word rule needs here | GRA1BRF1 orders |
| `They must be stopped .` | `They must be stopped.` | a space before the full stop | MCC7BRF1 orders |
| `tMay 3, 3045` | `\tMay 3, 3045` | a tab escape that lost its backslash | BIG1BRF1 orders |
| `/p was telling` | `\p was telling` | the player's name, its mark written with the wrong slash; the same text writes it right a paragraph above. The archive has no other mark written so (`no_screen_shows_a_mark_with_the_wrong_slash`) | RANQCAM1 news |
| `Hansons Rough-Riders` | `Hanson's Roughriders` | as the same paragraph reads in NOVICE1 and in this text's own title | TRA1CAM1 body ×2, TRAWCAM1 body ×2 |
| `Rough-Rider` | `Roughrider` | as the same paragraph reads in NOVICE1 | TRA1CAM1 body, TRAWCAM1 body |
| `inexperienced Mechwarriors` | `inexperienced MechWarriors` | as the same paragraph reads in NOVICE1 | TRA1CAM1 body, TRAWCAM1 body |
| `their own Mechs` | `their own 'Mechs` | as the same paragraph reads in NOVICE1 | TRA1CAM1 body, TRAWCAM1 body |
| `experienced Mechwarrior` | `experienced MechWarrior` | as the same paragraph reads in NOVICE1 | TRA1CAM1 body, TRAWCAM1 body |

## Left as written

| What | Where | Why |
| --- | --- | --- |
| The developers' notes | the 17 `*BIO` resources | Personal notes in their authors' voices (`cuz`, `makin'`, lines in German and Spanish, e-mail addresses). Not proofread. |
| Corrupted transmissions | `IVA3BRF1`, `IVA5BRF1` orders | The damage (`cont*@ct paymen?s`, `wiXl`) is the story's. |
| `JANDEX MERCENTILE CORPORATION` | `MASBCAM1` body | Probably *Mercantile*, but it is a company's name. Uncertain. |
| `Alexandr Kerensky` / `Aleksandr Kerensky` | `RANQCAM1` news / `SIG2BRF1` orders | One of each; the archive does not settle it. Uncertain. |
| `Hansen’s Roughriders` | `PILOT21` biography | Elsewhere `Hanson's` (29 times). A unit's name in a personnel file. Uncertain. |
| `New Caladonia` | `MAS5CAM1` body | A world's name, written the same way twice. Uncertain. |
| `Gehngis`, `Matt Mamias`, `Kobiyashi` | `PILOT11`, `PILOT24`, `PILOT15` | A pilot's own name or callsign. |
| `Mechwarrior`, `Battlemech`, `Dropship`, `Comstar` | throughout | House-style variants of `MechWarrior`, `BattleMech`, `DropShip`, `ComStar`, mixed by the authors. Corrected only in `TRA1CAM1`/`TRAWCAM1`, whose paragraph the authors themselves corrected in `NOVICE1`. |
| `‘Mech` with an opening quote | personnel biographies | Authored punctuation, legible. |
| `Guerilla`, `proto-types`, `Sept` | several | Accepted variants and an abbreviation. |
| Unshown mission records | `Urk`, `Yar!`, `Fail fail.`, `wol1are3` | Internal trigger records with no player-facing line. |
| Double spaces after a full stop | throughout | The authors' typing; the layout collapses them. |

The method: every lower-case word of the corpus was checked against the en-US and en-GB
Hunspell word lists, capitalised words were read by hand, and patterns were run for doubled
words, a space before punctuation, a missing space after it, the article before a vowel or
consonant, doubled-consonant slips (`equiped`) and common wrong words (`preform`, `you're`).
