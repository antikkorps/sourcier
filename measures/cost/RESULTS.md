# Cost of `indexall` on synthetic stores

Measured on Linux 6.18.33.2-microsoft-standard-WSL2 x86_64, Intel Core 5 120U (12 logical CPUs), rustc 1.95.0, release profile. Revision `0d4d3c2ec9a5e090d3c9a5b9ae6e4a5e08a8f279`. Five runs per measurement; 270 raw records in `results.jsonl`.

Times are milliseconds. RSS is peak RSS of the named process in MiB. `series` times are query-only after one open; its wall time and RSS describe the whole series process. Memory conclusions use `query-process`, a fresh open + one query.

## Store sizes

| corpus | passages | file bytes |
|---|---:|---:|
| ordinary | 100000 | 26540522 |
| ordinary | 200000 | 53192122 |
| ordinary | 400000 | 106495322 |
| dense | 100000 | 25388922 |
| dense | 200000 | 50888922 |
| dense | 400000 | 101888922 |

## Open-only processes

| corpus | passages | median open ms [min, max] | median RSS MiB | max RSS MiB |
|---|---:|---:|---:|---:|
| ordinary | 100000 | 230.283 [203.711, 268.630] | 97.4 | 97.4 |
| ordinary | 200000 | 454.751 [428.614, 664.865] | 192.1 | 192.1 |
| ordinary | 400000 | 1335.987 [1233.708, 1385.086] | 381.4 | 381.5 |
| dense | 100000 | 266.769 [225.388, 272.842] | 97.2 | 97.2 |
| dense | 200000 | 495.315 [426.954, 556.326] | 192.5 | 192.5 |
| dense | 400000 | 998.114 [887.222, 1318.371] | 383.1 | 383.1 |

## Fresh open + one query

| corpus | passages | query | median open ms | median query ms | median RSS MiB | max RSS MiB |
|---|---:|---|---:|---:|---:|---:|
| ordinary | 100000 | distinct texts | 250.309 | 6.885 | 97.4 | 97.5 |
| ordinary | 200000 | distinct texts | 687.453 | 15.607 | 192.1 | 192.1 |
| ordinary | 400000 | distinct texts | 1166.454 | 37.379 | 381.5 | 381.5 |
| ordinary | 100000 | rare | 222.075 | 6.138 | 97.3 | 97.4 |
| ordinary | 200000 | rare | 564.997 | 13.887 | 192.1 | 192.1 |
| ordinary | 400000 | rare | 958.396 | 30.116 | 381.5 | 381.5 |
| dense | 100000 | dense any | 319.885 | 109.713 | 101.9 | 102.0 |
| dense | 200000 | dense any | 584.456 | 236.813 | 201.9 | 202.0 |
| dense | 400000 | dense any | 1025.588 | 513.529 | 401.8 | 401.8 |
| dense | 100000 | dense texts all | 298.584 | 60.460 | 102.0 | 102.0 |
| dense | 200000 | dense texts all | 625.635 | 177.295 | 201.9 | 202.0 |
| dense | 400000 | dense texts all | 1029.365 | 448.154 | 401.8 | 401.8 |

## Repeated queries after one open

Each cell is median [minimum, maximum] query time in ms.

| corpus | query | mode | each | 100k | 200k | 400k |
|---|---|---|---|---:|---:|---:|
| ordinary | 32 words | any | passage | 83.579 [44.832, 145.542] | 138.175 [108.545, 143.865] | 418.457 [373.547, 559.593] |
| ordinary | absent | any | passage | 4.761 [4.374, 8.384] | 12.910 [9.110, 18.600] | 19.752 [18.672, 21.965] |
| ordinary | all | all | passage | 9.325 [7.139, 10.528] | 19.224 [18.372, 27.343] | 40.281 [30.618, 53.978] |
| ordinary | distinct texts | any | text | 10.007 [4.312, 13.742] | 12.052 [10.200, 16.044] | 25.474 [19.283, 28.146] |
| ordinary | every | any | passage | 19.778 [5.519, 38.642] | 12.685 [11.151, 14.282] | 35.186 [29.569, 38.664] |
| ordinary | phrase | any | passage | 16.629 [11.950, 27.087] | 17.541 [15.484, 33.035] | 46.637 [35.100, 140.886] |
| ordinary | rare | any | passage | 9.397 [5.358, 15.948] | 11.032 [10.036, 14.111] | 28.922 [20.053, 37.625] |
| ordinary | tenth | any | passage | 5.758 [4.446, 6.578] | 11.909 [9.903, 12.330] | 20.048 [18.626, 26.172] |
| dense | dense all | all | passage | 110.515 [79.518, 173.300] | 182.245 [163.901, 220.998] | 407.437 [386.111, 495.140] |
| dense | dense any | any | passage | 157.219 [67.436, 169.468] | 267.951 [250.938, 276.115] | 465.827 [422.894, 496.490] |
| dense | dense texts all | all | text | 62.130 [59.302, 69.968] | 175.626 [153.822, 211.480] | 423.481 [368.679, 467.080] |
| dense | dense texts any | any | text | 63.784 [58.960, 82.274] | 155.403 [138.743, 172.445] | 352.356 [294.887, 360.946] |

## Doubling ratios

Ratios are computed from the medians above. A ratio above 2 is called out rather than hidden by an average.

| corpus | query | 100k→200k | 200k→400k |
|---|---|---:|---:|
| ordinary | 32 words (any/passage) | 1.65 | 3.03 |
| ordinary | absent (any/passage) | 2.71 | 1.53 |
| ordinary | all (all/passage) | 2.06 | 2.10 |
| ordinary | distinct texts (any/text) | 1.20 | 2.11 |
| ordinary | every (any/passage) | 0.64 | 2.77 |
| ordinary | phrase (any/passage) | 1.05 | 2.66 |
| ordinary | rare (any/passage) | 1.17 | 2.62 |
| ordinary | tenth (any/passage) | 2.07 | 1.68 |
| dense | dense all (all/passage) | 1.65 | 2.24 |
| dense | dense any (any/passage) | 1.70 | 1.74 |
| dense | dense texts all (all/text) | 2.83 | 2.41 |
| dense | dense texts any (any/text) | 2.44 | 2.27 |

Fresh-process RSS doubles almost exactly (median ratios 1.97–1.99). Several query-time ratios exceed 2, including ordinary `32 words` at 200k→400k (3.03), ordinary `every` at 200k→400k (2.77), dense `dense texts all` at 100k→200k (2.83), and dense `dense texts any` at both doublings (2.44, 2.27). The ranges are wide, so these are baseline observations, not proof of an algorithmic regression or of a safe optimization target.
