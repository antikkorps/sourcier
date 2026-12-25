# Cost of `indexall` on synthetic stores

Measured on Linux 6.18.33.2-microsoft-standard-WSL2 x86_64, Intel Core 5 120U (12 logical CPUs), rustc 1.95.0, release profile. Revision `2a8be2f759d305cb0c1c69c30c6901c053645649`. Five runs per query measurement and one preparation per store; 276 raw records in `results.jsonl`.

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
| ordinary | 100000 | 75.018 | 250.534 | 83.8 |
| ordinary | 200000 | 202.927 | 527.719 | 165.6 |
| ordinary | 400000 | 393.649 | 1094.070 | 329.0 |
| dense | 100000 | 75.924 | 270.290 | 79.2 |
| dense | 200000 | 188.798 | 600.144 | 156.5 |
| dense | 400000 | 677.474 | 1525.670 | 311.0 |

## Open-only processes

| corpus | passages | median open ms [min, max] | median RSS MiB | max RSS MiB |
|---|---:|---:|---:|---:|
| ordinary | 100000 | 249.353 [214.120, 299.090] | 97.4 | 97.5 |
| ordinary | 200000 | 457.363 [455.333, 463.098] | 192.1 | 192.1 |
| ordinary | 400000 | 918.344 [882.049, 946.132] | 381.5 | 381.5 |
| dense | 100000 | 250.709 [236.909, 266.162] | 97.2 | 97.2 |
| dense | 200000 | 508.112 [485.706, 602.347] | 192.5 | 192.5 |
| dense | 400000 | 1049.099 [984.958, 1054.114] | 383.1 | 383.1 |

## Fresh open + one query

| corpus | passages | query | median open ms | median query ms | median RSS MiB | max RSS MiB |
|---|---:|---|---:|---:|---:|---:|
| ordinary | 100000 | distinct texts | 228.238 | 5.367 | 97.4 | 97.5 |
| ordinary | 200000 | distinct texts | 471.810 | 13.951 | 192.1 | 192.1 |
| ordinary | 400000 | distinct texts | 1064.655 | 28.544 | 381.5 | 381.5 |
| ordinary | 100000 | single word | 236.594 | 5.998 | 97.4 | 97.4 |
| ordinary | 200000 | single word | 437.625 | 12.621 | 192.1 | 192.1 |
| ordinary | 400000 | single word | 1220.378 | 30.499 | 381.4 | 381.5 |
| dense | 100000 | dense any | 257.208 | 88.159 | 101.9 | 102.0 |
| dense | 200000 | dense any | 507.453 | 235.738 | 201.9 | 201.9 |
| dense | 400000 | dense any | 1019.899 | 538.125 | 401.8 | 401.8 |
| dense | 100000 | dense texts all | 256.561 | 63.827 | 101.9 | 102.0 |
| dense | 200000 | dense texts all | 564.304 | 166.628 | 201.9 | 201.9 |
| dense | 400000 | dense texts all | 1103.579 | 440.519 | 401.8 | 401.8 |

## Repeated queries after one open

Each cell is median [minimum, maximum] query time in ms.

| corpus | query | mode | each | 100k | 200k | 400k |
|---|---|---|---|---:|---:|---:|
| ordinary | 32 words | any | passage | 48.300 [44.080, 61.214] | 167.478 [118.629, 189.792] | 316.544 [272.951, 347.670] |
| ordinary | absent word | any | passage | 4.303 [3.547, 5.346] | 10.148 [7.708, 13.860] | 19.316 [17.198, 20.263] |
| ordinary | all | all | passage | 6.662 [6.157, 7.140] | 14.756 [13.515, 18.441] | 27.488 [25.149, 29.140] |
| ordinary | common word | any | passage | 5.114 [4.673, 6.321] | 10.311 [9.870, 11.907] | 20.635 [19.464, 29.378] |
| ordinary | distinct texts | any | text | 3.924 [3.481, 4.498] | 9.859 [8.368, 10.002] | 17.705 [16.954, 17.979] |
| ordinary | every tenth | any | passage | 4.921 [4.270, 5.902] | 8.844 [8.604, 9.138] | 26.130 [18.167, 26.379] |
| ordinary | phrase | any | passage | 9.530 [7.572, 16.382] | 20.083 [18.210, 38.375] | 37.919 [34.819, 49.639] |
| ordinary | single word | any | passage | 4.715 [3.941, 5.155] | 7.988 [7.911, 17.510] | 19.930 [18.087, 24.716] |
| dense | dense all | all | passage | 138.844 [102.620, 164.612] | 212.043 [185.914, 222.220] | 477.356 [282.609, 508.547] |
| dense | dense any | any | passage | 171.402 [135.544, 215.877] | 188.559 [169.773, 240.980] | 401.648 [389.318, 502.871] |
| dense | dense texts all | all | text | 93.706 [73.569, 162.928] | 133.999 [109.788, 165.455] | 389.408 [344.242, 457.116] |
| dense | dense texts any | any | text | 105.276 [67.814, 114.585] | 217.884 [132.892, 281.570] | 417.251 [339.883, 466.466] |

## Lecture

All queries scan every passage. Labels describe the synthetic text, not selectivity: single word, common word and absent word have similar cost because ranking reads the whole store.

The repeated-query cells are consecutive samples in fixed order, not independent fresh-process runs. No doubling-ratio table is reported because those ratios are noise in this protocol.

Fresh-process RSS records cover only the selected specs: ordinary `single word` and `distinct texts`, dense `dense any` and `dense texts all`. Other query/mode combinations do not have fresh-process RSS records.
