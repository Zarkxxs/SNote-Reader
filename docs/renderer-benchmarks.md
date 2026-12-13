# SDOCX renderer comparison

Compared the published 1.2.0 and 1.2.1 tags on Windows x64 with one 11-page, 12.3 MiB note containing handwriting and embedded pictures. The test document stays local. All figures are medians. Versions ran in alternating order in separate processes, with the same inputs and warm filesystem caches.

## Native desktop

Four measured runs per version, using the release build of the actual reader engine. Opening includes parsing, layout, page ratios and the ink palette. The first-page time includes opening and producing a 960-pixel-wide bitmap. Each render pass covers all 11 pages. Timings exclude hashing, UI painting, scrolling and network access.

| Measurement | 1.2.0 | 1.2.1 |
| --- | ---: | ---: |
| Open | 41.35 ms | 40.97 ms |
| First page ready | 372.96 ms | 370.69 ms |
| Original, 960 px | 3.592 s | 3.566 s |
| Green ink, 175% width | 3.843 s | 3.820 s |
| Zoom, 1440 px | 4.625 s | 4.584 s |
| Light paper | 3.603 s | 3.560 s |
| Dark paper | 3.574 s | 3.558 s |
| All 55 renders | 19.243 s | 19.111 s |
| Peak process working set | 94.39 MiB | 93.95 MiB |

One 1.2.1 ink pass took 4.446 s. The small median speed difference is within the observed variation. All 55 bitmap dimensions and pixel hashes matched across every run.

## WebAssembly

Six measured runs per version using Node 25.2.1 on Windows, comparing the WASM assets in the current Android APK with the official npm 1.2.1 package. This measures the renderer through DocumentSession, without WebView, Android UI, image decoding by the browser or JavaScript ink adjustment.

| Measurement | 1.2.0 | 1.2.1 |
| --- | ---: | ---: |
| WASM initialization | 45.52 ms | 45.34 ms |
| Open session | 146.24 ms | 146.19 ms |
| First SVG including init and open | 336.38 ms | 335.87 ms |
| All 33 SVG renders | 2.897 s | 2.914 s |
| Peak process working set | 237.06 MiB | 219.16 MiB |

All 33 SVG hashes matched across runs. Peak Node working set decreased 7.6%. SVG time increased 0.6%. These measurements cannot predict Android memory use or compare native bitmap production directly with SVG generation.

## Repeating the test

Use the corresponding SDK checkout and Cargo lockfile for each version. Run the same harness at both versions. For WASM copy the package JS glue to a file with an .mjs extension and use its matching WASM file.

    cargo run --locked --release --manifest-path native/Cargo.toml --example bench_reader -- sample.sdocx
    node tools/bench-wasm.mjs sdocx.mjs sdocx_bg.wasm sample.sdocx

Both programs emit JSON with milliseconds and hashes for each page. For memory measurements run the compiled native executable directly or run Node, then record PeakWorkingSetSize for that process via GetProcessMemoryInfo before closing its process handle. Use the same machine and repeat with more documents before drawing conclusions about other workloads.
