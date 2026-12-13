# Q7: Mechs' boxes, the current rule against field 0

Every Mech chassis the missions place (51), drawn from the archive's models as the client stands them (feet offset and the pose's contact lift). The current rule centres the box half its `+0xE1C` extent over the feet; field 0 centres it at the chassis's `MGEO` field 0, the original's origin. Both are sized by the extent. Poses: standing (idle), the run cycle's deepest crouch and its tallest stride, jumping (the client draws no jump pose: the run cycle in the air, the box moving with the feet, so its numbers are the run's), and fallen at 66 and 82 degrees, the shipped chassis' landing range. Heights in world cm over the feet.

| chassis | extent | field 0 | pose | model | current: middle, cover | field 0: middle, cover | field 0 no worse |
| --- | ---: | ---: | --- | --- | --- | --- | --- |
| assassin | 510 | 522 | standing | -1..1027 | held, 0.99 | held, 0.99 | NO |
| assassin | 510 | 522 | crouched (run, lowest) | -1..950 | held, 1.00 | held, 0.99 | NO |
| assassin | 510 | 522 | striding (run, tallest) | -1..1096 | held, 0.93 | held, 0.93 | yes |
| assassin | 510 | 522 | jumping (the run in the air) | -1..950 | held, 1.00 | held, 0.99 | NO |
| assassin | 510 | 522 | fallen 66 | -210..532 | held, 0.72 | held, 0.70 | NO |
| assassin | 510 | 522 | fallen 82 | -246..305 | held, 0.55 | held, 0.53 | NO |
| atlas | 810 | 818 | standing | -1..1415 | held, 1.00 | held, 0.99 | NO |
| atlas | 810 | 818 | crouched (run, lowest) | -1..1352 | held, 1.00 | held, 0.99 | NO |
| atlas | 810 | 818 | striding (run, tallest) | -1..1518 | held, 1.00 | held, 0.99 | NO |
| atlas | 810 | 818 | jumping (the run in the air) | -1..1352 | held, 1.00 | held, 0.99 | NO |
| atlas | 810 | 818 | fallen 66 | -304..709 | held, 0.70 | held, 0.69 | NO |
| atlas | 810 | 818 | fallen 82 | -376..398 | held, 0.51 | held, 0.50 | NO |
| awesome | 730 | 740 | standing | 1..1364 | held, 1.00 | held, 0.99 | NO |
| awesome | 730 | 740 | crouched (run, lowest) | 1..1275 | held, 1.00 | held, 0.99 | NO |
| awesome | 730 | 740 | striding (run, tallest) | 1..1418 | held, 1.00 | held, 0.99 | NO |
| awesome | 730 | 740 | jumping (the run in the air) | 1..1275 | held, 1.00 | held, 0.99 | NO |
| awesome | 730 | 740 | fallen 66 | -224..750 | held, 0.77 | held, 0.76 | NO |
| awesome | 730 | 740 | fallen 82 | -492..450 | MISSED, 0.48 | MISSED, 0.47 | NO |
| bodyarmr | 125 | 130 | standing | 1..217 | held, 1.00 | held, 0.98 | NO |
| bodyarmr | 125 | 130 | crouched (run, lowest) | 1..205 | held, 1.00 | held, 0.98 | NO |
| bodyarmr | 125 | 130 | striding (run, tallest) | 1..226 | held, 1.00 | held, 0.98 | NO |
| bodyarmr | 125 | 130 | jumping (the run in the air) | 1..205 | held, 1.00 | held, 0.98 | NO |
| bodyarmr | 125 | 130 | fallen 66 | -44..106 | held, 0.70 | held, 0.67 | NO |
| bodyarmr | 125 | 130 | fallen 82 | -48..54 | held, 0.53 | MISSED, 0.48 | NO |
| bombader | 540 | 551 | standing | 0..973 | held, 1.00 | held, 0.99 | NO |
| bombader | 540 | 551 | crouched (run, lowest) | 0..843 | held, 1.00 | held, 0.99 | NO |
| bombader | 540 | 551 | striding (run, tallest) | 0..1026 | held, 1.00 | held, 0.99 | NO |
| bombader | 540 | 551 | jumping (the run in the air) | 0..843 | held, 1.00 | held, 0.99 | NO |
| bombader | 540 | 551 | fallen 66 | -208..535 | held, 0.72 | held, 0.70 | NO |
| bombader | 540 | 551 | fallen 82 | -226..300 | held, 0.57 | held, 0.55 | NO |
| catapult | 640 | 654 | standing | 0..1075 | held, 1.00 | held, 0.99 | NO |
| catapult | 640 | 654 | crouched (run, lowest) | 0..1083 | held, 1.00 | held, 0.99 | NO |
| catapult | 640 | 654 | striding (run, tallest) | 0..1368 | held, 0.94 | held, 0.94 | yes |
| catapult | 640 | 654 | jumping (the run in the air) | 0..1083 | held, 1.00 | held, 0.99 | NO |
| catapult | 640 | 654 | fallen 66 | -343..657 | held, 0.66 | held, 0.64 | NO |
| catapult | 640 | 654 | fallen 82 | -452..416 | MISSED, 0.48 | MISSED, 0.46 | NO |
| cauldron | 490 | 505 | standing | 1..979 | held, 1.00 | held, 0.99 | NO |
| cauldron | 490 | 505 | crouched (run, lowest) | 1..961 | held, 1.00 | held, 0.99 | NO |
| cauldron | 490 | 505 | striding (run, tallest) | 1..1049 | held, 0.93 | held, 0.94 | yes |
| cauldron | 490 | 505 | jumping (the run in the air) | 1..961 | held, 1.00 | held, 0.99 | NO |
| cauldron | 490 | 505 | fallen 66 | -310..435 | held, 0.58 | held, 0.56 | NO |
| cauldron | 490 | 505 | fallen 82 | -449..242 | MISSED, 0.35 | MISSED, 0.33 | NO |
| centurio | 550 | 560 | standing | 0..1152 | held, 0.95 | held, 0.95 | yes |
| centurio | 550 | 560 | crouched (run, lowest) | 0..1091 | held, 1.00 | held, 0.99 | NO |
| centurio | 550 | 560 | striding (run, tallest) | 0..1206 | held, 0.91 | held, 0.91 | yes |
| centurio | 550 | 560 | jumping (the run in the air) | 0..1091 | held, 1.00 | held, 0.99 | NO |
| centurio | 550 | 560 | fallen 66 | -172..778 | held, 0.82 | held, 0.81 | NO |
| centurio | 550 | 560 | fallen 82 | -226..496 | held, 0.69 | held, 0.67 | NO |
| cicada | 620 | 630 | standing | 1..970 | held, 1.00 | held, 0.99 | NO |
| cicada | 620 | 630 | crouched (run, lowest) | 1..1023 | held, 1.00 | held, 0.99 | NO |
| cicada | 620 | 630 | striding (run, tallest) | 1..1143 | held, 1.00 | held, 0.99 | NO |
| cicada | 620 | 630 | jumping (the run in the air) | 1..1023 | held, 1.00 | held, 0.99 | NO |
| cicada | 620 | 630 | fallen 66 | -146..557 | held, 0.79 | held, 0.78 | NO |
| cicada | 620 | 630 | fallen 82 | -275..409 | held, 0.60 | held, 0.58 | NO |
| clint | 510 | 527 | standing | 0..1000 | held, 1.00 | held, 0.98 | NO |
| clint | 510 | 527 | crouched (run, lowest) | 0..930 | held, 1.00 | held, 0.98 | NO |
| clint | 510 | 527 | striding (run, tallest) | 0..1033 | held, 0.99 | held, 0.98 | NO |
| clint | 510 | 527 | jumping (the run in the air) | 0..930 | held, 1.00 | held, 0.98 | NO |
| clint | 510 | 527 | fallen 66 | -184..462 | held, 0.72 | held, 0.69 | NO |
| clint | 510 | 527 | fallen 82 | -265..220 | MISSED, 0.45 | MISSED, 0.42 | NO |
| commando | 500 | 513 | standing | 0..934 | held, 1.00 | held, 0.99 | NO |
| commando | 500 | 513 | crouched (run, lowest) | 0..878 | held, 1.00 | held, 0.99 | NO |
| commando | 500 | 513 | striding (run, tallest) | 0..989 | held, 1.00 | held, 0.99 | NO |
| commando | 500 | 513 | jumping (the run in the air) | 0..878 | held, 1.00 | held, 0.99 | NO |
| commando | 500 | 513 | fallen 66 | -187..446 | held, 0.70 | held, 0.68 | NO |
| commando | 500 | 513 | fallen 82 | -207..232 | held, 0.53 | MISSED, 0.50 | NO |
| crab | 495 | 504 | standing | 0..901 | held, 1.00 | held, 0.99 | NO |
| crab | 495 | 504 | crouched (run, lowest) | 0..938 | held, 1.00 | held, 0.99 | NO |
| crab | 495 | 504 | striding (run, tallest) | 0..1093 | held, 0.91 | held, 0.91 | yes |
| crab | 495 | 504 | jumping (the run in the air) | 0..938 | held, 1.00 | held, 0.99 | NO |
| crab | 495 | 504 | fallen 66 | -291..816 | held, 0.74 | held, 0.73 | NO |
| crab | 495 | 504 | fallen 82 | -461..629 | held, 0.58 | held, 0.57 | NO |
| dragon | 680 | 690 | standing | 0..1325 | held, 1.00 | held, 0.99 | NO |
| dragon | 680 | 690 | crouched (run, lowest) | 0..1276 | held, 1.00 | held, 0.99 | NO |
| dragon | 680 | 690 | striding (run, tallest) | 0..1440 | held, 0.94 | held, 0.94 | yes |
| dragon | 680 | 690 | jumping (the run in the air) | 0..1276 | held, 1.00 | held, 0.99 | NO |
| dragon | 680 | 690 | fallen 66 | -276..897 | held, 0.76 | held, 0.76 | NO |
| dragon | 680 | 690 | fallen 82 | -390..573 | held, 0.59 | held, 0.58 | NO |
| dumbfuck | 100 | 50 | standing | 0..0 | held, 0.00 | held, 0.00 | yes |
| dumbfuck | 100 | 50 | crouched (run, lowest) | 0..0 | held, 0.00 | held, 0.00 | yes |
| dumbfuck | 100 | 50 | striding (run, tallest) | 0..0 | held, 0.00 | held, 0.00 | yes |
| dumbfuck | 100 | 50 | jumping (the run in the air) | 0..0 | held, 0.00 | held, 0.00 | yes |
| dumbfuck | 100 | 50 | fallen 66 | -86..43 | MISSED, 0.33 | held, 0.72 | yes |
| dumbfuck | 100 | 50 | fallen 82 | -93..47 | MISSED, 0.33 | held, 0.69 | yes |
| executnr | 715 | 721 | standing | -1..1320 | held, 1.00 | held, 0.99 | NO |
| executnr | 715 | 721 | crouched (run, lowest) | -1..1249 | held, 1.00 | held, 0.99 | NO |
| executnr | 715 | 721 | striding (run, tallest) | -1..1399 | held, 1.00 | held, 1.00 | NO |
| executnr | 715 | 721 | jumping (the run in the air) | -1..1249 | held, 1.00 | held, 0.99 | NO |
| executnr | 715 | 721 | fallen 66 | -268..817 | held, 0.75 | held, 0.75 | NO |
| executnr | 715 | 721 | fallen 82 | -351..490 | held, 0.58 | held, 0.58 | NO |
| firemoth | 520 | 532 | standing | 0..920 | held, 1.00 | held, 0.99 | NO |
| firemoth | 520 | 532 | crouched (run, lowest) | 0..786 | held, 1.00 | held, 0.98 | NO |
| firemoth | 520 | 532 | striding (run, tallest) | 0..958 | held, 1.00 | held, 0.99 | NO |
| firemoth | 520 | 532 | jumping (the run in the air) | 0..786 | held, 1.00 | held, 0.98 | NO |
| firemoth | 520 | 532 | fallen 66 | -121..570 | held, 0.83 | held, 0.81 | NO |
| firemoth | 520 | 532 | fallen 82 | -228..391 | held, 0.63 | held, 0.61 | NO |
| flashman | 570 | 582 | standing | 0..1112 | held, 1.00 | held, 0.99 | NO |
| flashman | 570 | 582 | crouched (run, lowest) | 0..1043 | held, 1.00 | held, 0.99 | NO |
| flashman | 570 | 582 | striding (run, tallest) | 0..1159 | held, 0.98 | held, 0.98 | yes |
| flashman | 570 | 582 | jumping (the run in the air) | 0..1043 | held, 1.00 | held, 0.99 | NO |
| flashman | 570 | 582 | fallen 66 | -289..607 | held, 0.68 | held, 0.66 | NO |
| flashman | 570 | 582 | fallen 82 | -313..357 | held, 0.53 | held, 0.52 | NO |
| gargoyle | 700 | 750 | standing | 1..1260 | held, 1.00 | held, 0.96 | NO |
| gargoyle | 700 | 750 | crouched (run, lowest) | 1..1173 | held, 1.00 | held, 0.96 | NO |
| gargoyle | 700 | 750 | striding (run, tallest) | 1..1389 | held, 1.00 | held, 0.96 | NO |
| gargoyle | 700 | 750 | jumping (the run in the air) | 1..1173 | held, 1.00 | held, 0.96 | NO |
| gargoyle | 700 | 750 | fallen 66 | -320..732 | held, 0.70 | held, 0.65 | NO |
| gargoyle | 700 | 750 | fallen 82 | -366..431 | held, 0.54 | MISSED, 0.48 | NO |
| grizzly | 630 | 640 | standing | 0..1108 | held, 1.00 | held, 0.99 | NO |
| grizzly | 630 | 640 | crouched (run, lowest) | 0..999 | held, 1.00 | held, 0.99 | NO |
| grizzly | 630 | 640 | striding (run, tallest) | 0..1161 | held, 1.00 | held, 0.99 | NO |
| grizzly | 630 | 640 | jumping (the run in the air) | 0..999 | held, 1.00 | held, 0.99 | NO |
| grizzly | 630 | 640 | fallen 66 | -227..551 | held, 0.71 | held, 0.70 | NO |
| grizzly | 630 | 640 | fallen 82 | -467..284 | MISSED, 0.38 | MISSED, 0.36 | NO |
| hellbrgr | 500 | 550 | standing | 0..1109 | held, 0.90 | held, 0.90 | yes |
| hellbrgr | 500 | 550 | crouched (run, lowest) | 0..1062 | held, 0.94 | held, 0.94 | yes |
| hellbrgr | 500 | 550 | striding (run, tallest) | 0..1183 | held, 0.85 | held, 0.85 | yes |
| hellbrgr | 500 | 550 | jumping (the run in the air) | 0..1062 | held, 0.94 | held, 0.94 | yes |
| hellbrgr | 500 | 550 | fallen 66 | -167..728 | held, 0.81 | held, 0.76 | NO |
| hellbrgr | 500 | 550 | fallen 82 | -181..454 | held, 0.71 | held, 0.64 | NO |
| hnchback | 590 | 600 | standing | 0..1093 | held, 1.00 | held, 0.99 | NO |
| hnchback | 590 | 600 | crouched (run, lowest) | 0..906 | held, 1.00 | held, 0.99 | NO |
| hnchback | 590 | 600 | striding (run, tallest) | 0..1101 | held, 1.00 | held, 0.99 | NO |
| hnchback | 590 | 600 | jumping (the run in the air) | 0..906 | held, 1.00 | held, 0.99 | NO |
| hnchback | 590 | 600 | fallen 66 | -153..537 | held, 0.78 | held, 0.76 | NO |
| hnchback | 590 | 600 | fallen 82 | -206..270 | held, 0.57 | held, 0.55 | NO |
| isjenner | 630 | 636 | standing | 0..933 | held, 1.00 | held, 0.99 | NO |
| isjenner | 630 | 636 | crouched (run, lowest) | 0..720 | held, 1.00 | held, 0.99 | NO |
| isjenner | 630 | 636 | striding (run, tallest) | 0..994 | held, 1.00 | held, 0.99 | NO |
| isjenner | 630 | 636 | jumping (the run in the air) | 0..720 | held, 1.00 | held, 0.99 | NO |
| isjenner | 630 | 636 | fallen 66 | -125..612 | held, 0.83 | held, 0.82 | NO |
| isjenner | 630 | 636 | fallen 82 | -281..390 | held, 0.58 | held, 0.57 | NO |
| jagermec | 500 | 510 | standing | 1..1012 | held, 0.99 | held, 0.99 | yes |
| jagermec | 500 | 510 | crouched (run, lowest) | 1..980 | held, 1.00 | held, 0.99 | NO |
| jagermec | 500 | 510 | striding (run, tallest) | 1..1098 | held, 0.91 | held, 0.91 | yes |
| jagermec | 500 | 510 | jumping (the run in the air) | 1..980 | held, 1.00 | held, 0.99 | NO |
| jagermec | 500 | 510 | fallen 66 | -218..712 | held, 0.77 | held, 0.75 | NO |
| jagermec | 500 | 510 | fallen 82 | -244..467 | held, 0.66 | held, 0.64 | NO |
| javelin | 550 | 560 | standing | -2..1023 | held, 1.00 | held, 0.99 | NO |
| javelin | 550 | 560 | crouched (run, lowest) | -2..952 | held, 1.00 | held, 0.99 | NO |
| javelin | 550 | 560 | striding (run, tallest) | -2..1080 | held, 1.00 | held, 0.99 | NO |
| javelin | 550 | 560 | jumping (the run in the air) | -2..952 | held, 1.00 | held, 0.99 | NO |
| javelin | 550 | 560 | fallen 66 | -205..488 | held, 0.70 | held, 0.69 | NO |
| javelin | 550 | 560 | fallen 82 | -266..246 | MISSED, 0.48 | MISSED, 0.46 | NO |
| kitfox | 600 | 614 | standing | -1..824 | held, 1.00 | held, 0.98 | NO |
| kitfox | 600 | 614 | crouched (run, lowest) | -1..957 | held, 1.00 | held, 0.98 | NO |
| kitfox | 600 | 614 | striding (run, tallest) | -1..1040 | held, 1.00 | held, 0.99 | NO |
| kitfox | 600 | 614 | jumping (the run in the air) | -1..957 | held, 1.00 | held, 0.98 | NO |
| kitfox | 600 | 614 | fallen 66 | -311..533 | held, 0.63 | held, 0.62 | NO |
| kitfox | 600 | 614 | fallen 82 | -470..484 | held, 0.51 | MISSED, 0.49 | NO |
| kodiak | 710 | 720 | standing | 0..1363 | held, 1.00 | held, 0.99 | NO |
| kodiak | 710 | 720 | crouched (run, lowest) | 0..1255 | held, 1.00 | held, 0.99 | NO |
| kodiak | 710 | 720 | striding (run, tallest) | 0..1422 | held, 1.00 | held, 0.99 | NO |
| kodiak | 710 | 720 | jumping (the run in the air) | 0..1255 | held, 1.00 | held, 0.99 | NO |
| kodiak | 710 | 720 | fallen 66 | -199..657 | held, 0.77 | held, 0.76 | NO |
| kodiak | 710 | 720 | fallen 82 | -408..361 | MISSED, 0.47 | MISSED, 0.46 | NO |
| lineback | 670 | 672 | standing | 0..1153 | held, 1.00 | held, 1.00 | NO |
| lineback | 670 | 672 | crouched (run, lowest) | 0..1135 | held, 1.00 | held, 1.00 | NO |
| lineback | 670 | 672 | striding (run, tallest) | 0..1325 | held, 1.00 | held, 1.00 | NO |
| lineback | 670 | 672 | jumping (the run in the air) | 0..1135 | held, 1.00 | held, 1.00 | NO |
| lineback | 670 | 672 | fallen 66 | -348..831 | held, 0.70 | held, 0.70 | NO |
| lineback | 670 | 672 | fallen 82 | -524..612 | held, 0.54 | held, 0.54 | NO |
| maddog | 660 | 671 | standing | 0..1080 | held, 1.00 | held, 0.99 | NO |
| maddog | 660 | 671 | crouched (run, lowest) | 0..1121 | held, 1.00 | held, 0.99 | NO |
| maddog | 660 | 671 | striding (run, tallest) | 0..1335 | held, 0.99 | held, 0.99 | yes |
| maddog | 660 | 671 | jumping (the run in the air) | 0..1121 | held, 1.00 | held, 0.99 | NO |
| maddog | 660 | 671 | fallen 66 | -250..796 | held, 0.76 | held, 0.75 | NO |
| maddog | 660 | 671 | fallen 82 | -271..537 | held, 0.66 | held, 0.65 | NO |
| mauler | 830 | 840 | standing | 0..1429 | held, 1.00 | held, 0.99 | NO |
| mauler | 830 | 840 | crouched (run, lowest) | 0..1326 | held, 1.00 | held, 0.99 | NO |
| mauler | 830 | 840 | striding (run, tallest) | 0..1460 | held, 1.00 | held, 0.99 | NO |
| mauler | 830 | 840 | jumping (the run in the air) | 0..1326 | held, 1.00 | held, 0.99 | NO |
| mauler | 830 | 840 | fallen 66 | -221..674 | held, 0.75 | held, 0.74 | NO |
| mauler | 830 | 840 | fallen 82 | -537..376 | MISSED, 0.41 | MISSED, 0.40 | NO |
| mongoose | 440 | 452 | standing | 1..866 | held, 1.00 | held, 0.99 | NO |
| mongoose | 440 | 452 | crouched (run, lowest) | -21..757 | held, 0.97 | held, 0.96 | NO |
| mongoose | 440 | 452 | striding (run, tallest) | 1..995 | held, 0.88 | held, 0.89 | yes |
| mongoose | 440 | 452 | jumping (the run in the air) | -21..757 | held, 0.97 | held, 0.96 | NO |
| mongoose | 440 | 452 | fallen 66 | -159..423 | held, 0.73 | held, 0.71 | NO |
| mongoose | 440 | 452 | fallen 82 | -172..311 | held, 0.64 | held, 0.62 | NO |
| naga | 690 | 700 | standing | 0..1353 | held, 1.00 | held, 0.99 | NO |
| naga | 690 | 700 | crouched (run, lowest) | 0..1270 | held, 1.00 | held, 0.99 | NO |
| naga | 690 | 700 | striding (run, tallest) | 0..1412 | held, 0.98 | held, 0.98 | yes |
| naga | 690 | 700 | jumping (the run in the air) | 0..1270 | held, 1.00 | held, 0.99 | NO |
| naga | 690 | 700 | fallen 66 | -269..620 | held, 0.70 | held, 0.69 | NO |
| naga | 690 | 700 | fallen 82 | -292..321 | held, 0.52 | held, 0.51 | NO |
| nova | 600 | 675 | standing | -1..765 | held, 1.00 | held, 0.90 | NO |
| nova | 600 | 675 | crouched (run, lowest) | -1..770 | held, 1.00 | held, 0.90 | NO |
| nova | 600 | 675 | striding (run, tallest) | -1..942 | held, 1.00 | held, 0.92 | NO |
| nova | 600 | 675 | jumping (the run in the air) | -1..770 | held, 1.00 | held, 0.90 | NO |
| nova | 600 | 675 | fallen 66 | -323..542 | held, 0.63 | held, 0.54 | NO |
| nova | 600 | 675 | fallen 82 | -371..446 | held, 0.55 | MISSED, 0.45 | NO |
| orion | 580 | 590 | standing | 0..1376 | held, 0.84 | held, 0.84 | yes |
| orion | 580 | 590 | crouched (run, lowest) | 0..1311 | held, 0.88 | held, 0.88 | yes |
| orion | 580 | 590 | striding (run, tallest) | 0..1407 | held, 0.82 | held, 0.82 | yes |
| orion | 580 | 590 | jumping (the run in the air) | 0..1311 | held, 0.88 | held, 0.88 | yes |
| orion | 580 | 590 | fallen 66 | -162..822 | held, 0.84 | held, 0.83 | NO |
| orion | 580 | 590 | fallen 82 | -334..476 | held, 0.59 | held, 0.58 | NO |
| panther | 510 | 527 | standing | 0..1018 | held, 1.00 | held, 0.98 | NO |
| panther | 510 | 527 | crouched (run, lowest) | 0..958 | held, 1.00 | held, 0.98 | NO |
| panther | 510 | 527 | striding (run, tallest) | 0..1056 | held, 0.97 | held, 0.97 | yes |
| panther | 510 | 527 | jumping (the run in the air) | 0..958 | held, 1.00 | held, 0.98 | NO |
| panther | 510 | 527 | fallen 66 | -184..554 | held, 0.75 | held, 0.73 | NO |
| panther | 510 | 527 | fallen 82 | -343..293 | MISSED, 0.46 | MISSED, 0.43 | NO |
| phantom | 690 | 700 | standing | 0..996 | held, 1.00 | held, 0.99 | NO |
| phantom | 690 | 700 | crouched (run, lowest) | 0..936 | held, 1.00 | held, 0.99 | NO |
| phantom | 690 | 700 | striding (run, tallest) | 0..1047 | held, 1.00 | held, 0.99 | NO |
| phantom | 690 | 700 | jumping (the run in the air) | 0..936 | held, 1.00 | held, 0.99 | NO |
| phantom | 690 | 700 | fallen 66 | -164..588 | held, 0.78 | held, 0.77 | NO |
| phantom | 690 | 700 | fallen 82 | -178..386 | held, 0.68 | held, 0.67 | NO |
| quikdraw | 605 | 615 | standing | 0..1072 | held, 1.00 | held, 0.99 | NO |
| quikdraw | 605 | 615 | crouched (run, lowest) | 0..992 | held, 1.00 | held, 0.99 | NO |
| quikdraw | 605 | 615 | striding (run, tallest) | 0..1100 | held, 1.00 | held, 0.99 | NO |
| quikdraw | 605 | 615 | jumping (the run in the air) | 0..992 | held, 1.00 | held, 0.99 | NO |
| quikdraw | 605 | 615 | fallen 66 | -161..515 | held, 0.76 | held, 0.75 | NO |
| quikdraw | 605 | 615 | fallen 82 | -174..253 | held, 0.59 | held, 0.57 | NO |
| savanna | 500 | 109 | standing | 0..384 | held, 1.00 | held, 1.00 | yes |
| savanna | 500 | 109 | crouched (run, lowest) | 0..384 | held, 1.00 | held, 1.00 | yes |
| savanna | 500 | 109 | striding (run, tallest) | 0..384 | held, 1.00 | held, 1.00 | yes |
| savanna | 500 | 109 | jumping (the run in the air) | 0..384 | held, 1.00 | held, 1.00 | yes |
| savanna | 500 | 109 | fallen 66 | -564..714 | held, 0.56 | held, 0.78 | yes |
| savanna | 500 | 109 | fallen 82 | -633..660 | held, 0.51 | held, 0.77 | yes |
| sentinel | 620 | 632 | standing | 1..993 | held, 1.00 | held, 0.99 | NO |
| sentinel | 620 | 632 | crouched (run, lowest) | 1..886 | held, 1.00 | held, 0.99 | NO |
| sentinel | 620 | 632 | striding (run, tallest) | 1..1075 | held, 1.00 | held, 0.99 | NO |
| sentinel | 620 | 632 | jumping (the run in the air) | 1..886 | held, 1.00 | held, 0.99 | NO |
| sentinel | 620 | 632 | fallen 66 | -142..640 | held, 0.82 | held, 0.80 | NO |
| sentinel | 620 | 632 | fallen 82 | -319..394 | held, 0.55 | held, 0.54 | NO |
| stalker | 760 | 771 | standing | -1..1322 | held, 1.00 | held, 0.99 | NO |
| stalker | 760 | 771 | crouched (run, lowest) | -1..1237 | held, 1.00 | held, 0.99 | NO |
| stalker | 760 | 771 | striding (run, tallest) | -1..1433 | held, 1.00 | held, 0.99 | NO |
| stalker | 760 | 771 | jumping (the run in the air) | -1..1237 | held, 1.00 | held, 0.99 | NO |
| stalker | 760 | 771 | fallen 66 | -181..1153 | held, 0.86 | held, 0.86 | NO |
| stalker | 760 | 771 | fallen 82 | -465..857 | held, 0.65 | held, 0.64 | NO |
| strmcrow | 660 | 672 | standing | 0..1138 | held, 1.00 | held, 0.99 | NO |
| strmcrow | 660 | 672 | crouched (run, lowest) | 0..1236 | held, 1.00 | held, 0.99 | NO |
| strmcrow | 660 | 672 | striding (run, tallest) | 0..1500 | held, 0.88 | held, 0.88 | yes |
| strmcrow | 660 | 672 | jumping (the run in the air) | 0..1236 | held, 1.00 | held, 0.99 | NO |
| strmcrow | 660 | 672 | fallen 66 | -462..656 | held, 0.59 | held, 0.58 | NO |
| strmcrow | 660 | 672 | fallen 82 | -501..553 | held, 0.52 | held, 0.51 | NO |
| summoner | 500 | 550 | standing | 1..1134 | held, 0.88 | held, 0.88 | yes |
| summoner | 500 | 550 | crouched (run, lowest) | 1..1054 | held, 0.95 | held, 0.95 | yes |
| summoner | 500 | 550 | striding (run, tallest) | 1..1163 | held, 0.86 | held, 0.86 | yes |
| summoner | 500 | 550 | jumping (the run in the air) | 1..1054 | held, 0.95 | held, 0.95 | yes |
| summoner | 500 | 550 | fallen 66 | -157..670 | held, 0.81 | held, 0.75 | NO |
| summoner | 500 | 550 | fallen 82 | -200..384 | held, 0.66 | held, 0.57 | NO |
| thug | 622 | 632 | standing | 0..1205 | held, 1.00 | held, 0.99 | NO |
| thug | 622 | 632 | crouched (run, lowest) | 0..1075 | held, 1.00 | held, 0.99 | NO |
| thug | 622 | 632 | striding (run, tallest) | 0..1224 | held, 1.00 | held, 0.99 | NO |
| thug | 622 | 632 | jumping (the run in the air) | 0..1075 | held, 1.00 | held, 0.99 | NO |
| thug | 622 | 632 | fallen 66 | -111..659 | held, 0.86 | held, 0.84 | NO |
| thug | 622 | 632 | fallen 82 | -211..397 | held, 0.65 | held, 0.64 | NO |
| timbrwlf | 545 | 550 | standing | -1..1154 | held, 0.94 | held, 0.94 | yes |
| timbrwlf | 545 | 550 | crouched (run, lowest) | -1..1185 | held, 0.92 | held, 0.92 | yes |
| timbrwlf | 545 | 550 | striding (run, tallest) | -1..1375 | held, 0.79 | held, 0.79 | yes |
| timbrwlf | 545 | 550 | jumping (the run in the air) | -1..1185 | held, 0.92 | held, 0.92 | yes |
| timbrwlf | 545 | 550 | fallen 66 | -261..636 | held, 0.71 | held, 0.70 | NO |
| timbrwlf | 545 | 550 | fallen 82 | -324..415 | held, 0.56 | held, 0.55 | NO |
| trebuche | 550 | 560 | standing | -1..1025 | held, 1.00 | held, 0.99 | NO |
| trebuche | 550 | 560 | crouched (run, lowest) | -1..967 | held, 1.00 | held, 0.99 | NO |
| trebuche | 550 | 560 | striding (run, tallest) | -1..1077 | held, 1.00 | held, 0.99 | NO |
| trebuche | 550 | 560 | jumping (the run in the air) | -1..967 | held, 1.00 | held, 0.99 | NO |
| trebuche | 550 | 560 | fallen 66 | -205..450 | held, 0.69 | held, 0.67 | NO |
| trebuche | 550 | 560 | fallen 82 | -269..232 | MISSED, 0.46 | MISSED, 0.44 | NO |
| urbanmec | 450 | 469 | standing | -2..919 | held, 0.98 | held, 0.98 | yes |
| urbanmec | 450 | 469 | crouched (run, lowest) | -2..886 | held, 1.00 | held, 0.98 | NO |
| urbanmec | 450 | 469 | striding (run, tallest) | -2..976 | held, 0.92 | held, 0.92 | yes |
| urbanmec | 450 | 469 | jumping (the run in the air) | -2..886 | held, 1.00 | held, 0.98 | NO |
| urbanmec | 450 | 469 | fallen 66 | -184..514 | held, 0.74 | held, 0.71 | NO |
| urbanmec | 450 | 469 | fallen 82 | -296..341 | held, 0.54 | held, 0.51 | NO |
| vehiclei | 450 | 226 | standing | 0..318 | held, 1.00 | held, 1.00 | yes |
| vehiclei | 450 | 226 | crouched (run, lowest) | 0..318 | held, 1.00 | held, 1.00 | yes |
| vehiclei | 450 | 226 | striding (run, tallest) | 0..318 | held, 1.00 | held, 1.00 | yes |
| vehiclei | 450 | 226 | jumping (the run in the air) | 0..318 | held, 1.00 | held, 1.00 | yes |
| vehiclei | 450 | 226 | fallen 66 | -447..640 | held, 0.59 | held, 0.79 | yes |
| vehiclei | 450 | 226 | fallen 82 | -500..663 | held, 0.57 | held, 0.76 | yes |
| victor | 810 | 816 | standing | 0..1483 | held, 1.00 | held, 1.00 | NO |
| victor | 810 | 816 | crouched (run, lowest) | 0..1380 | held, 1.00 | held, 1.00 | NO |
| victor | 810 | 816 | striding (run, tallest) | 0..1516 | held, 1.00 | held, 1.00 | NO |
| victor | 810 | 816 | jumping (the run in the air) | 0..1380 | held, 1.00 | held, 1.00 | NO |
| victor | 810 | 816 | fallen 66 | -218..819 | held, 0.79 | held, 0.78 | NO |
| victor | 810 | 816 | fallen 82 | -389..482 | held, 0.55 | held, 0.55 | NO |
| vindicat | 590 | 598 | standing | 0..1071 | held, 1.00 | held, 0.99 | NO |
| vindicat | 590 | 598 | crouched (run, lowest) | 0..1005 | held, 1.00 | held, 0.99 | NO |
| vindicat | 590 | 598 | striding (run, tallest) | 0..1135 | held, 1.00 | held, 0.99 | NO |
| vindicat | 590 | 598 | jumping (the run in the air) | 0..1005 | held, 1.00 | held, 0.99 | NO |
| vindicat | 590 | 598 | fallen 66 | -218..513 | held, 0.70 | held, 0.69 | NO |
| vindicat | 590 | 598 | fallen 82 | -237..270 | held, 0.53 | held, 0.52 | NO |
| warhawk | 700 | 750 | standing | 0..1218 | held, 1.00 | held, 0.96 | NO |
| warhawk | 700 | 750 | crouched (run, lowest) | 0..1286 | held, 1.00 | held, 0.96 | NO |
| warhawk | 700 | 750 | striding (run, tallest) | 0..1444 | held, 0.97 | held, 0.97 | NO |
| warhawk | 700 | 750 | jumping (the run in the air) | 0..1286 | held, 1.00 | held, 0.96 | NO |
| warhawk | 700 | 750 | fallen 66 | -533..643 | held, 0.55 | held, 0.50 | NO |
| warhawk | 700 | 750 | fallen 82 | -759..541 | MISSED, 0.42 | MISSED, 0.38 | NO |
| whitwort | 590 | 601 | standing | -1..1115 | held, 1.00 | held, 0.99 | NO |
| whitwort | 590 | 601 | crouched (run, lowest) | -1..1037 | held, 1.00 | held, 0.99 | NO |
| whitwort | 590 | 601 | striding (run, tallest) | -1..1180 | held, 1.00 | held, 0.99 | NO |
| whitwort | 590 | 601 | jumping (the run in the air) | -1..1037 | held, 1.00 | held, 0.99 | NO |
| whitwort | 590 | 601 | fallen 66 | -228..527 | held, 0.70 | held, 0.68 | NO |
| whitwort | 590 | 601 | fallen 82 | -247..304 | held, 0.55 | held, 0.53 | NO |
| zeus | 795 | 803 | standing | -1..1502 | held, 1.00 | held, 0.99 | NO |
| zeus | 795 | 803 | crouched (run, lowest) | -1..1383 | held, 1.00 | held, 0.99 | NO |
| zeus | 795 | 803 | striding (run, tallest) | -1..1554 | held, 1.00 | held, 0.99 | NO |
| zeus | 795 | 803 | jumping (the run in the air) | -1..1383 | held, 1.00 | held, 0.99 | NO |
| zeus | 795 | 803 | fallen 66 | -195..676 | held, 0.78 | held, 0.77 | NO |
| zeus | 795 | 803 | fallen 82 | -321..379 | held, 0.54 | held, 0.53 | NO |

**Field 0 is no worse in 51 of 306 cases.** It stands -391 to 75 cm over the current centre (median 10), so the box rises that much and covers a little less of the model.

| pose | cases | field 0 no worse | middles lost | middles gained | most cover lost | mean cover, current | mean cover, field 0 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| crouched | 51 | 7 | 0 | 0 | 0.097 | 0.974 | 0.962 |
| fallen | 102 | 6 | 5 | 2 | 0.092 | 0.633 | 0.630 |
| jumping | 51 | 7 | 0 | 0 | 0.097 | 0.974 | 0.962 |
| standing | 51 | 10 | 0 | 0 | 0.098 | 0.970 | 0.959 |
| striding | 51 | 21 | 0 | 0 | 0.080 | 0.948 | 0.941 |
