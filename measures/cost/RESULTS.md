# Cost of `indexall` on synthetic stores

Measured on Linux 6.18.33.2-microsoft-standard-WSL2 x86_64, Intel Core 5 120U (12 logical CPUs), rustc 1.95.0, release profile. Revision `0c564648b96e3ec8484c82fc080e7e0b191bea61`. Five runs per query measurement and one preparation per store; 276 raw records in `results.jsonl`.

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
| ordinary | 100000 | 85.156 | 227.753 | 83.8 |
| ordinary | 200000 | 138.908 | 450.376 | 165.6 |
| ordinary | 400000 | 338.972 | 1011.354 | 329.1 |
| dense | 100000 | 59.000 | 232.570 | 79.2 |
| dense | 200000 | 133.469 | 532.550 | 156.5 |
| dense | 400000 | 460.608 | 1217.695 | 311.0 |

## Open-only processes

| corpus | passages | median open ms [min, max] | median RSS MiB | max RSS MiB |
|---|---:|---:|---:|---:|
| ordinary | 100000 | 212.509 [190.911, 220.644] | 97.4 | 97.4 |
| ordinary | 200000 | 427.361 [408.796, 522.167] | 192.1 | 192.1 |
| ordinary | 400000 | 882.586 [853.818, 902.024] | 381.5 | 381.5 |
| dense | 100000 | 223.025 [210.729, 227.743] | 97.2 | 97.2 |
| dense | 200000 | 469.792 [448.739, 576.420] | 192.4 | 192.5 |
| dense | 400000 | 1002.311 [945.282, 1047.729] | 383.1 | 383.1 |

## Fresh open + one query

| corpus | passages | query | median open ms | median query ms | median RSS MiB | max RSS MiB |
|---|---:|---|---:|---:|---:|---:|
| ordinary | 100000 | distinct texts | 214.606 | 5.387 | 97.4 | 97.4 |
| ordinary | 200000 | distinct texts | 458.245 | 11.474 | 192.1 | 192.1 |
| ordinary | 400000 | distinct texts | 897.358 | 24.833 | 381.5 | 381.5 |
| ordinary | 100000 | rare | 223.415 | 5.901 | 97.4 | 97.4 |
| ordinary | 200000 | rare | 643.507 | 16.830 | 192.1 | 192.1 |
| ordinary | 400000 | rare | 910.706 | 24.981 | 381.5 | 381.5 |
| dense | 100000 | dense any | 234.834 | 79.108 | 101.9 | 102.0 |
| dense | 200000 | dense any | 483.955 | 182.936 | 201.9 | 201.9 |
| dense | 400000 | dense any | 986.304 | 424.323 | 401.8 | 401.8 |
| dense | 100000 | dense texts all | 239.230 | 56.610 | 101.9 | 102.0 |
| dense | 200000 | dense texts all | 473.936 | 159.910 | 201.9 | 201.9 |
| dense | 400000 | dense texts all | 988.872 | 327.279 | 401.8 | 401.9 |

## Repeated queries after one open

Each cell is median [minimum, maximum] query time in ms.

| corpus | query | mode | each | 100k | 200k | 400k |
|---|---|---|---|---:|---:|---:|
| ordinary | 32 words | any | passage | 40.242 [35.823, 123.823] | 95.780 [73.232, 144.812] | 320.937 [281.037, 444.432] |
| ordinary | absent | any | passage | 6.261 [5.210, 7.325] | 12.503 [9.673, 15.838] | 16.913 [16.832, 18.426] |
| ordinary | all | all | passage | 7.622 [5.480, 9.801] | 21.579 [17.224, 27.809] | 27.609 [25.579, 28.936] |
| ordinary | distinct texts | any | text | 3.678 [3.414, 3.990] | 15.738 [14.772, 20.342] | 19.093 [18.251, 19.670] |
| ordinary | every | any | passage | 4.752 [4.538, 5.179] | 11.305 [10.771, 11.928] | 20.663 [19.676, 21.440] |
| ordinary | phrase | any | passage | 12.554 [7.721, 20.843] | 20.694 [17.776, 64.389] | 35.097 [32.665, 36.392] |
| ordinary | rare | any | passage | 4.095 [3.740, 5.688] | 8.952 [8.335, 13.368] | 17.873 [17.167, 23.514] |
| ordinary | tenth | any | passage | 4.244 [3.929, 4.456] | 10.597 [8.302, 12.360] | 18.611 [17.264, 19.896] |
| dense | dense all | all | passage | 73.715 [58.192, 75.484] | 141.015 [133.460, 171.017] | 475.183 [391.761, 497.550] |
| dense | dense any | any | passage | 82.426 [66.888, 126.232] | 154.657 [144.106, 205.594] | 312.659 [289.514, 442.685] |
| dense | dense texts all | all | text | 56.236 [46.541, 56.945] | 105.218 [98.565, 132.654] | 334.606 [238.391, 439.605] |
| dense | dense texts any | any | text | 46.303 [45.296, 56.128] | 101.639 [96.189, 105.622] | 383.074 [307.964, 439.946] |

## Doubling ratios

Ratios are computed from the medians above. A ratio above 2 is called out rather than hidden by an average.

| corpus | query | 100k→200k | 200k→400k |
|---|---|---:|---:|
| ordinary | 32 words (any/passage) | 2.38 | 3.35 |
| ordinary | absent (any/passage) | 2.00 | 1.35 |
| ordinary | all (all/passage) | 2.83 | 1.28 |
| ordinary | distinct texts (any/text) | 4.28 | 1.21 |
| ordinary | every (any/passage) | 2.38 | 1.83 |
| ordinary | phrase (any/passage) | 1.65 | 1.70 |
| ordinary | rare (any/passage) | 2.19 | 2.00 |
| ordinary | tenth (any/passage) | 2.50 | 1.76 |
| dense | dense all (all/passage) | 1.91 | 3.37 |
| dense | dense any (any/passage) | 1.88 | 2.02 |
| dense | dense texts all (all/text) | 1.87 | 3.18 |
| dense | dense texts any (any/text) | 2.20 | 3.77 |

Fresh-process RSS doubles almost exactly (median ratios 1.97–1.99) for the selected fresh-process specs only: ordinary `rare` and `distinct texts`, dense `dense any` and `dense texts all`. Other query/mode combinations do not have fresh-process RSS records. Several query-time ratios exceed 2; the table above gives their values. The ranges are wide, so these are baseline observations, not proof of an algorithmic regression or of a safe optimization target.
