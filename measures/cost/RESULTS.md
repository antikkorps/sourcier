# Cost of `indexall` on synthetic stores

Measured on Linux 6.18.33.2-microsoft-standard-WSL2 x86_64, Intel Core 5 120U (12 logical CPUs), rustc 1.95.0, release profile. Revision `befe0db07b46505ae9a32105339603911b56c0eb`. Five runs per query measurement and one preparation per store; 276 raw records in `results.jsonl`.

Times are milliseconds. RSS is peak RSS of the named process in MiB. `series` times are query-only after one open; its repeats are consecutive samples in fixed order, not independent fresh-process runs. Its wall time and RSS describe the whole series process. Memory conclusions use `query-process`, a fresh open + one query.

## Store sizes

| corpus | passages | file bytes |
|---|---:|---:|
| ordinary | 100000 | 26540522 |
| ordinary | 200000 | 53192122 |
| ordinary | 400000 | 106495322 |
| dense | 100000 | 25388922 |
| dense | 200000 | 50888922 |
| dense | 400000 | 101888922 |

## Preparation (one run per store)

| corpus | passages | commit ms | wall ms | peak RSS MiB |
|---|---:|---:|---:|---:|
| ordinary | 100000 | 78.252 | 251.238 | 83.9 |
| ordinary | 200000 | 185.415 | 703.021 | 165.5 |
| ordinary | 400000 | 4010.483 | 4761.394 | 329.1 |
| dense | 100000 | 894.230 | 1207.573 | 79.3 |
| dense | 200000 | 2784.690 | 3175.921 | 156.5 |
| dense | 400000 | 5137.125 | 6038.496 | 311.0 |

## Open-only processes

| corpus | passages | median open ms [min, max] | median RSS MiB | max RSS MiB |
|---|---:|---:|---:|---:|
| ordinary | 100000 | 236.490 [223.369, 293.176] | 97.4 | 97.5 |
| ordinary | 200000 | 501.071 [424.796, 749.957] | 192.1 | 192.2 |
| ordinary | 400000 | 1068.391 [966.815, 1079.457] | 381.4 | 381.5 |
| dense | 100000 | 240.015 [220.207, 280.968] | 97.2 | 97.2 |
| dense | 200000 | 478.834 [466.591, 669.401] | 192.5 | 192.5 |
| dense | 400000 | 1147.587 [917.424, 1753.533] | 383.1 | 383.1 |

## Fresh open + one query

| corpus | passages | query | median open ms | median query ms | median RSS MiB | max RSS MiB |
|---|---:|---|---:|---:|---:|---:|
| ordinary | 100000 | distinct texts | 222.108 | 5.764 | 97.4 | 97.4 |
| ordinary | 200000 | distinct texts | 486.739 | 12.736 | 192.1 | 192.2 |
| ordinary | 400000 | distinct texts | 942.818 | 27.486 | 381.5 | 381.5 |
| ordinary | 100000 | rare | 230.866 | 5.968 | 97.4 | 97.4 |
| ordinary | 200000 | rare | 500.985 | 13.554 | 192.1 | 192.1 |
| ordinary | 400000 | rare | 992.308 | 29.278 | 381.5 | 381.5 |
| dense | 100000 | dense any | 239.726 | 83.761 | 101.9 | 102.0 |
| dense | 200000 | dense any | 481.964 | 232.138 | 201.9 | 201.9 |
| dense | 400000 | dense any | 945.519 | 436.925 | 401.7 | 401.8 |
| dense | 100000 | dense texts all | 238.699 | 56.913 | 101.9 | 102.0 |
| dense | 200000 | dense texts all | 484.793 | 175.959 | 201.9 | 201.9 |
| dense | 400000 | dense texts all | 913.154 | 396.385 | 401.8 | 401.8 |

## Repeated queries after one open

Each cell is median [minimum, maximum] query time in ms.

| corpus | query | mode | each | 100k | 200k | 400k |
|---|---|---|---|---:|---:|---:|
| ordinary | 32 words | any | passage | 88.426 [44.195, 110.490] | 154.925 [127.060, 227.813] | 271.666 [218.876, 433.071] |
| ordinary | absent | any | passage | 3.704 [3.447, 4.373] | 9.016 [8.347, 9.720] | 26.556 [18.483, 37.335] |
| ordinary | all | all | passage | 6.977 [6.527, 9.484] | 13.384 [11.143, 14.687] | 29.356 [27.548, 49.309] |
| ordinary | distinct texts | any | text | 4.036 [3.880, 4.814] | 9.550 [8.775, 10.683] | 18.191 [17.610, 19.737] |
| ordinary | every | any | passage | 4.798 [4.479, 6.895] | 10.058 [9.171, 17.854] | 28.027 [26.240, 30.855] |
| ordinary | phrase | any | passage | 7.810 [7.131, 25.592] | 16.998 [15.722, 20.384] | 40.996 [35.863, 44.693] |
| ordinary | rare | any | passage | 3.867 [3.569, 6.793] | 10.333 [8.346, 12.127] | 21.232 [19.108, 28.589] |
| ordinary | tenth | any | passage | 5.421 [4.815, 5.846] | 8.774 [8.205, 9.577] | 22.200 [19.411, 27.055] |
| dense | dense all | all | passage | 93.236 [74.407, 119.237] | 193.094 [179.854, 202.518] | 401.601 [290.178, 441.460] |
| dense | dense any | any | passage | 80.116 [71.695, 93.114] | 194.991 [139.788, 233.499] | 370.939 [281.383, 497.491] |
| dense | dense texts all | all | text | 62.816 [55.705, 87.712] | 288.001 [152.479, 306.113] | 313.101 [282.138, 382.949] |
| dense | dense texts any | any | text | 67.945 [52.550, 98.048] | 162.315 [148.025, 221.230] | 335.044 [304.023, 368.983] |

## Doubling ratios

Ratios are computed from the medians above. A ratio above 2 is called out rather than hidden by an average.

| corpus | query | 100k→200k | 200k→400k |
|---|---|---:|---:|
| ordinary | 32 words (any/passage) | 1.75 | 1.75 |
| ordinary | absent (any/passage) | 2.43 | 2.95 |
| ordinary | all (all/passage) | 1.92 | 2.19 |
| ordinary | distinct texts (any/text) | 2.37 | 1.90 |
| ordinary | every (any/passage) | 2.10 | 2.79 |
| ordinary | phrase (any/passage) | 2.18 | 2.41 |
| ordinary | rare (any/passage) | 2.67 | 2.05 |
| ordinary | tenth (any/passage) | 1.62 | 2.53 |
| dense | dense all (all/passage) | 2.07 | 2.08 |
| dense | dense any (any/passage) | 2.43 | 1.90 |
| dense | dense texts all (all/text) | 4.58 | 1.09 |
| dense | dense texts any (any/text) | 2.39 | 2.06 |

Fresh-process RSS doubles almost exactly (median ratios 1.97–1.99) for the selected fresh-process specs only: ordinary `rare` and `distinct texts`, dense `dense any` and `dense texts all`. Other query/mode combinations do not have fresh-process RSS records. Several query-time ratios exceed 2; the table above gives their values. The ranges are wide, so these are baseline observations, not proof of an algorithmic regression or of a safe optimization target.
