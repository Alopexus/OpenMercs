# Q6: statics' boxes, the client's rule against the original's sphere

1467 statics with a drawn standing model, every mission scene. The client's box: half an extent over the contact position, sized by the extent of the actor that shares the static's slot number (375) or the 900 stand-in (1092). The sphere's: the node's world sphere's centre, sized by its radius (`0x100340EF` -> `0x10003C5E`), as the 16-bit build draws it; the 8-bit build's (`0x10025C50`) takes the same centre and half the radius (wave 5, A6). Both builds hold the box to half the view across, which no measure here reaches. `middle` and `whole` hold up and on the worse horizontal axis; `cover` is the mean of the smaller share covered; a box is too big past three times the model's half size and too small under a third of it.

| rule | middle held | whole | mean cover | mean half-size over the model's | too big | too small |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| client (current) | 994 (68%) | 311 (21%) | 0.55 | 1.48 | 237 (16%) | 396 (27%) |
| sphere (16-bit, Titanium) | 1463 (100%) | 1463 (100%) | 1.00 | 1.20 | 1 (0%) | 0 (0%) |
| half sphere (8-bit) | 1462 (100%) | 0 (0%) | 0.60 | 0.60 | 0 (0%) | 0 (0%) |

The twenty statics the client's box covers worst:

- bet1scn1 BET1ARE1#9 "5th Floor": client cover 0.00, sphere cover 1.00, model 5000x800x5000, extent 500 (a slot-sharing actor's), radius 3558
- bet1scn1 BET1ARE1#11 "6th Floor": client cover 0.00, sphere cover 1.00, model 5000x800x5000, extent 495 (a slot-sharing actor's), radius 3558
- bet1scn1 BET1ARE1#13 "7th Floor": client cover 0.00, sphere cover 1.00, model 5000x800x5000, extent 620 (a slot-sharing actor's), radius 3558
- bet1scn1 BET1ARE1#15 "8th Floor": client cover 0.00, sphere cover 1.00, model 5000x800x5000, extent 900 (the stand-in), radius 3558
- bet1scn1 BET1ARE1#17 "9th Floor": client cover 0.00, sphere cover 1.00, model 5000x800x5000, extent 900 (the stand-in), radius 3558
- bet1scn1 BET1ARE1#19 "10th Floor": client cover 0.00, sphere cover 1.00, model 5000x800x5000, extent 900 (the stand-in), radius 3558
- bet1scn1 BET1ARE1#31 "none": client cover 0.00, sphere cover 1.00, model 5002x600x5002, extent 900 (the stand-in), radius 3364
- bet1scn1 BET1ARE1#32 "none": client cover 0.00, sphere cover 1.00, model 5002x599x5002, extent 900 (the stand-in), radius 3364
- bet1scn1 BET1ARE1#33 "none": client cover 0.00, sphere cover 1.00, model 5002x599x5002, extent 900 (the stand-in), radius 3364
- bet1scn1 BET1ARE1#34 "none": client cover 0.00, sphere cover 1.00, model 5002x600x5002, extent 900 (the stand-in), radius 3364
- bet1scn1 BET1ARE1#35 "none": client cover 0.00, sphere cover 1.00, model 5002x599x5002, extent 900 (the stand-in), radius 3364
- bet1scn1 BET1ARE1#36 "none": client cover 0.00, sphere cover 1.00, model 5002x599x5002, extent 900 (the stand-in), radius 3364
- bet1scn1 BET1ARE1#37 "none": client cover 0.00, sphere cover 1.00, model 5002x600x5002, extent 900 (the stand-in), radius 3364
- bet4scn1 BET4ARE1#5 "Target: 3rd Floor": client cover 0.00, sphere cover 1.00, model 5000x800x5000, extent 500 (a slot-sharing actor's), radius 3558
- bet4scn1 BET4ARE1#9 "5th Floor": client cover 0.00, sphere cover 1.00, model 5000x800x5000, extent 500 (a slot-sharing actor's), radius 3558
- bet4scn1 BET4ARE1#11 "6th Floor": client cover 0.00, sphere cover 1.00, model 5000x800x5000, extent 1500 (a slot-sharing actor's), radius 3558
- bet4scn1 BET4ARE1#13 "7th Floor": client cover 0.00, sphere cover 1.00, model 5000x800x5000, extent 1500 (a slot-sharing actor's), radius 3558
- bet4scn1 BET4ARE1#15 "8th Floor": client cover 0.00, sphere cover 1.00, model 5000x800x5000, extent 495 (a slot-sharing actor's), radius 3558
- bet4scn1 BET4ARE1#17 "9th Floor": client cover 0.00, sphere cover 1.00, model 5000x800x5000, extent 900 (the stand-in), radius 3558
- bet4scn1 BET4ARE1#19 "10th Floor": client cover 0.00, sphere cover 1.00, model 5000x800x5000, extent 900 (the stand-in), radius 3558
