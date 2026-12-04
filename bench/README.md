# Benchmarks

Measurements that pdfblaze is held against: its [budgets](#budgets), [where its memory goes](#where-the-memory-goes) (`memory/heap`), [other engines](#other-engines-competitors) (`competitors/`) and the [results of 2026-11-01](#results-of-2026-11-01), taken before pdfblaze had any code.

## Budgets

The budgets of the plan, measured on pdfblaze alone: invoices with CSS 2.1 only (classic) and the invoice of `tools/gen.py` with flex, grid and margin boxes (modern CSS), with 3, 150 and 1,580 lines (classic) or 1,680 lines (modern CSS), which give 1, 10 and 100 pages. Render times come from `pdfblaze render --repeat` (one warm engine, the median of 200, 50 or 10 renders; the median of three processes), peak memory from the kernel's peak footprint and `wait4`'s peak RSS of the pdfblaze process, the start from Python starting `pdfblaze worker` and speaking its protocol.

Results of 2026-11-19 on an Apple M2 Pro, macOS 27, at commit 36c4647 (pdfblaze 0.2.0), with other jobs on the machine; the load average of the last minute is given:

| Budget | Target | Measured | Load |
|---|--:|--:|--:|
| Invoice with 1 page | ≤ 5 ms | 2.2 ms (modern CSS: 2.4 ms) | 1.1–1.4 |
| Invoice with 10 pages | ≤ 35 ms | 16.0 ms (16.4 ms) | 1.1–2.0 |
| Invoice with 100 pages | ≤ 300 ms | 172 ms (188 ms) | 1.1–2.0 |
| Each further page (from 10 to 100 pages) | ≤ 3 ms | 1.7 ms (1.9 ms) | 1.1–2.0 |
| Start of a new process until it is ready (`pdfblaze worker` to its first message) | ≤ 3 ms | 3.3 ms, of which 1.8 ms start any process (`/usr/bin/true`) | 2.4 |
| The same, until the first byte of a trivial PDF, minus the render | | 3.5 ms | 2.4 |
| Invoice with 1 page, with the start of the process | ≤ 10 ms | `pdfblaze render` 9.1 ms, the worker 8.5 ms | 2.3–2.4 |
| Peak memory at 100 pages, one render | ≤ 64 MB | **50 MB** footprint, 80 MB RSS (modern CSS: 60 MB, 90 MB); before computed values were shared 96 MB, 121 MB RSS (102 MB, 129 MB), before the earlier changes below 98 MB, 127 MB RSS (108 MB, 135 MB) | 17–21 |
| Peak memory at 100 pages, 21 renders by one worker | ≤ 64 MB | **103 MB** footprint (112 MB), freed memory that macOS's allocator keeps ([below](#memory-a-worker-keeps)); on Linux with glibc 68 MB RSS (modern CSS), as the worker hands it back | 20–21 |
| Binary size (macOS, arm64) | ≤ 30 MB | 25.3 MB | |

The two rows of peak memory were measured again after the changes described in [Where the memory goes](#where-the-memory-goes), on 2026-11-19 on the same machine under heavy load (other builds, a load average of 17 to 21), which changes memory little: one render (the median of three; seven renders of each binary in turn gave the same, 51 and 60 MB against 96 and 102 MB), 21 renders by one worker (the median of three). At 1 and 10 pages the peak is 9 and 14 MB footprint (20 and 25 MB RSS; before, 9 and 19 MB). One render of 100 pages is within the budget now. 21 renders in one worker are not on macOS, but what grows there is free memory that the allocator keeps, not memory in use: with `MallocLargeCache=0` in the worker's environment the 21 renders peak at 46 MB (56 MB), with `MallocSpaceEfficient=1` at 41 MB (51 MB). On Linux with glibc, where the worker hands free memory back after each document, `tools/worker-memory.py` measured a peak of 68 MB RSS over 21 renders of the modern invoice, 125 MB without it ([below](#memory-a-worker-keeps)); RSS also counts the binary's pages.

### Where the memory goes

Measured on the 100-page classic invoice (the modern one in parentheses) with `memory/heap`, a small program around the `pdfblaze` crate with [dhat](https://docs.rs/dhat) as its global allocator, and by sampling the footprint of `pdfblaze render` every few tenths of a millisecond against the render's `--timings`:

```sh
cd bench/memory/heap
cargo run --release -- peak invoice.html heap.json   # what is held at the peak; minutes
python3 peak.py heap.json                            # the same, by the code that allocated it
cargo run --release -- phases invoice.html           # the heap per phase
```

The heap peaks at 42 MB (50 MB) while the pages are laid out; before computed values were shared, it peaked at 78 MB (84 MB):

| Held at the peak | Heap | Before |
|---|--:|--:|
| Computed styles: 14,278 elements (13,488), each with a `ComputedStyle` of 8 bytes that shares its `ComputedValues` (2,712 bytes, 250 properties) with the elements of the same values | 0.6 MB (0.6 MB) | 37 MB (35 MB) |
| Styles that layout makes: the anonymous block around the text of each row of the modern invoice gets values of its own | – (4.4 MB) | – |
| The DOM | 6 MB (6 MB) | 6 MB (6 MB) |
| The fragments of the pages, the box tree and what table layout keeps until the table is done | 35 MB (38 MB) | 35 MB (43 MB) |

The footprint, which also counts memory the allocator holds after freeing it, reached 96 MB during layout and 100 MB while the PDF was written: the DOM and the computed styles were still held then, and the display lists of all pages until the end. Now the PDF's links, bookmarks, structure tree and metadata are taken from the DOM before the pages are painted, so that the DOM and the styles go with the laid-out pages before the PDF is written (while it is written, the heap peaked at 47 MB instead of 64, the footprint at 83 MB instead of 100); and the display list of a page goes once the page is written, unless the document has images (an image that turns out not to decode makes every page be drawn again). The PDFs are the same bytes (`tools/determinism.sh` and the benchmark invoices), and the render times did not change beyond the noise: `pdfblaze render --repeat 10` of both binaries in turn, six times each under load, gave medians of 0.97 and 1.03 times those before.

The peak was then that of layout, 96 MB footprint for the classic invoice and 102 MB for the modern one, most of it computed styles: 2.7 KB for each element, although the elements of a long document are mostly of a few kinds (the rows of a table, their cells, the items of a list) and come out of the cascade with the same values. The cascade already found them (a style was built once for each parent's class and list of declarations, and copied for the other elements), but each element kept a copy, because layout tells boxes apart by the address of their style. Now `ComputedStyle` is a handle of 8 bytes on `ComputedValues` that it shares copy on write, as Blink shares `ComputedStyleBase`'s groups: each element keeps a handle of its own, the elements of a class share one copy of the values, and a change to a style (layout makes styles for anonymous boxes, pseudo-elements and turned writing modes) copies the values first. Splitting the values into groups that are shared separately, as Blink does, would save more where styles differ in a few properties only, but in these invoices the values are shared whole. The heap at its peak fell from 78 to 42 MB (84 to 50 MB), the footprint from 96 to 51 MB (102 to 60 MB) and RSS from 120 to 79 MB (129 to 89 MB), all medians of seven renders of each binary in turn. The PDFs are the same bytes (`tools/determinism.sh`, 574 files, and the benchmark invoices of 1, 10 and 100 pages). The renders take less processor time, as 2.7 KB per element are no longer copied: with one thread (`RAYON_NUM_THREADS=1`), `pdfblaze render --repeat 10` of both binaries in turn, nine times each at a load average of 19 to 28, took 0.85 times the processor time before for the classic invoice, 0.95 for the modern one and 0.96 for the 10-page invoice (wall time 0.74, 0.88 and 0.84).

What is left is mostly layout: the fragments of the pages (their children's vectors alone are 6.5 MB), the line pieces of inline layout (4.4 MB cloned when lines are emitted) and the block containers of table cells. The next step for the modern invoice would be to share the values of the anonymous blocks that layout makes (4.4 MB, one for each row); and to drop the fragments of the pages as they are painted rather than when the PDF is written.

### Memory a worker keeps

These numbers were taken before computed values were shared; after it, a worker keeps 47 MB (76 MB RSS) at rest after one 100-page invoice and 105 MB (155 MB RSS) after 21 (before: 55 and 115 MB, measured the same way). After the 100-page invoice, a worker kept a footprint of 52 MB (125 MB RSS) at rest, and it stays there when small documents follow; after 20 more 100-page invoices it keeps 107 MB (198 MB RSS). It is not the engine's caches: after one or after 60 renders of the 100-page invoice, `vmmap -summary` counts the same 3.4 MB in 19,400 allocations in use (fonts, stylesheets, shaped text, prepared images). The rest is free memory that macOS's allocator keeps for later: empty regions of its small allocations, and its cache of freed large allocations ("Malloc Large (empty)" in `vmmap`), which grows with every large document. In one worker that rendered the 100-page invoice again and again, the footprint at rest was 54 MB after 1 render, 119 MB after 20, 241 MB after 60 and 264 MB after 150; after 20 renders it fell from 108 to 84 MB within 30 seconds of rest and to 45 MB after four minutes. RSS is higher still, because it also counts freed pages the system has not taken back yet.

| Setting in the worker's environment | At rest after 1 × 100 pages | After 20 × 100 pages | Peak |
|---|--:|--:|--:|
| none | 52 MB (125 MB RSS) | 107 MB (198 MB RSS) | 107 MB |
| `MallocLargeCache=0` | 14 MB (120 MB RSS) | 12 MB (121 MB RSS) | 91 MB |
| `MallocSpaceEfficient=1` | 6 MB (119 MB RSS) | 6 MB (119 MB RSS) | 86 MB |

`MallocNanoZone=0`, `MallocMaxMagazines=1` and `RAYON_NUM_THREADS=1` change nothing. With either setting above, the render times differed by no more than the noise of the busy machine they were compared on (load 10 to 13). On a quiet machine (load 3 to 9) they do cost time: with computed values shared, 21 renders of the modern 100-page invoice by one worker (the settings in turn, four rounds, medians) took 168 to 171 ms each and peaked at 116 to 120 MB footprint (173 to 176 MB RSS), kept at rest; with `MallocSpaceEfficient=1` they took 197 to 199 ms (16 to 19 % more) and peaked at 51 MB (92 MB RSS), 5 MB at rest; with `MallocLargeCache=0` 178 to 186 ms (1 to 9 % more), 56 MB (94 MB RSS), 12 MB at rest. `MallocSpaceEfficient=0` is the same as no setting.

`MallocLargeCache=0` was measured again on 2026-11-19, because a cost of a few percent would have been worth its memory: the same 21 renders, no setting and `MallocLargeCache=0` in alternation, 26 rounds with the order turned each round, under a load average of 5.5 to 23.5 (other builds; the machine was not quiet at any time). Per round, `MallocLargeCache=0` took 4.2 % more wall time per render in the median (quartiles −9 % and +30 %, so the wall time says little at this load) and 4.6 % more processor time (quartiles +0.4 % and +13 %), which depends less on how busy the machine is. The memory did not vary: a peak of 56 MB (93 MB RSS) and 12.6 MB at rest (87 MB RSS), against 119 MB (176 MB RSS) peak and at rest with no setting. More than the 3 % that would have made it the default; with the measurement before (1 to 9 % on a quiet machine), it points to a cost of about 4 to 5 %. So pdfblaze sets neither: where memory matters more than time on macOS, set one in the environment of the worker, or replace workers that have grown (below).

On macOS the worker does not hand freed memory back itself. `malloc_zone_pressure_relief(NULL, 0)`, which is to give back the free pages of all malloc zones, releases nothing on macOS 27: it returns 0 at once, and the footprint stays where it is, after the 100-page invoice in the worker as in a C program that frees a million small or forty 2 MB blocks first (the settings above give the large blocks back). A worker that has grown is replaced instead: the caller closes its input and starts a new one, for example after a number of documents or once the worker reports more resident memory than it should keep ([protocol.md](../docs/protocol.md)); the start costs 3 to 4 ms.

On Linux, where pdfblaze runs in production, glibc's allocator also keeps freed memory in its arenas (one per thread that allocates) and gives it back by itself only from the top of the heap; `malloc_trim(0)` gives back the free pages of all arenas. There is no maintained crate that wraps it safely, so `pdfblaze worker` calls it through `libc` in the one place of the workspace that allows unsafe code (`crates/pdfblaze-cli/src/memory.rs`, only for `target_env = "gnu"`), after it has sent the answer to each document, so that the caller does not wait for it. `PDFBLAZE_MALLOC_TRIM=0` turns it off. `tools/worker-memory.py` renders the modern invoice with 1,700 lines (100 pages) and the 1-page one through the worker and prints the resident size the worker reports with each answer (`rss`, `maxRss`, [protocol.md](../docs/protocol.md)), with the trim and without; the benchmark job of CI runs it on x86-64 and puts the table into the job summary. Measured on 2026-11-19 in Debian 12 (glibc 2.36, arm64) in a Linux virtual machine on the Mac (OrbStack), with three processors, in MB of RSS (`maxRss` in parentheses):

| Worker | With the trim | `PDFBLAZE_MALLOC_TRIM=0` |
|---|--:|--:|
| New worker, 1-page invoice | 16 (16) | 17 (17) |
| 100-page invoice | 63 (64) | 63 (64) |
| then the 1-page invoice | 18 (64) | 63 (64) |
| then 20 × the 100-page invoice | 68 (68) | 125 (125) |
| then the 1-page invoice | 20 (67) | 125 (125) |
| Time of a 100-page invoice, request to answer | 180 ms | 177 ms |

Without the trim, what the worker keeps after 20 large documents varied between runs (79 and 125 MB); with it, the worker keeps about as much as a new one. The time includes the trim after the document before and does not differ beyond the noise. Fixing glibc's thresholds instead (`MALLOC_TRIM_THRESHOLD_=131072`, `MALLOC_MMAP_THRESHOLD_=131072`, which keep glibc from raising them after large blocks are freed) did not help: 63 MB after the first 100-page invoice and 124 MB after 20 more. With musl (the static binaries for Alpine, built and run in Alpine), the worker keeps next to nothing without any call, 14 to 21 MB RSS after 20 large documents, but renders the 100-page invoice in 238 ms instead of 180.

## Pdfblaze

```sh
cargo build --release -p pdfblaze-cli
./target/release/pdfblaze render tests/corpus/invoice/invoice-3.html -o /tmp/invoice.pdf \
  --font-dir tests/fonts --timings --repeat 100
```

`--repeat` renders the document repeatedly with one warm engine and prints the median.

## Other engines (`competitors/`)

PlutoBook, fullbleed, fulgur and ironpress, through their Python packages in a Linux container. The image is x86-64 because PlutoBook only ships x86-64 wheels for Linux.

```sh
cd bench/competitors
mkdir -p fonts && cp ../../tests/fonts/Inter-Regular.ttf ../../tests/fonts/Inter-Bold.ttf fonts/
docker build --platform linux/amd64 -t pdfblaze-competitors .
# Scaling (0 to 300 invoice lines): documents n0.html … n300.html, generated with tools/gen.py
docker run --rm --platform linux/amd64 -v "$PWD:/bench" pdfblaze-competitors python /bench/scale.py pluto
```

| Script | Measures |
|---|---|
| `bench.py` | first render and warm median of one document |
| `scale.py` | render time over 0 to 300 invoice lines (fixed cost and cost per page) |
| `ablate.py`, `ablate2.py` | what the fixed cost per document consists of |
| `one.py` | renders a single document with one engine (for visual comparison) |
| `run-engines.sh` | all of the above inside a plain `python:3.13-slim` container, pinned to one CPU |

## Results of 2026-11-01

Taken before pdfblaze had any code, as the bar to clear. "Server" is an AMD EPYC-Rome virtual machine, pinned to one core; "Mac" is an Apple M3.

### Engines on the server (test invoice with standard CSS)

| Engine | 1 page, warm | 1 page, new process | 150 lines (10 pages) |
|---|---|---|---|
| PlutoBook (C++) | 27 ms | 40–56 ms | 55 ms |
| fullbleed (Rust) | 21 ms | 27–29 ms | 694 ms |
| fulgur (Rust) | 46 ms | 45–65 ms | 242 ms |
| ironpress (Rust) | 45 ms | 170–230 ms | 731 ms |
| mPDF (PHP), production invoice template | 80 ms | ~80 ms | 1.8 s (120 lines) |
| Chrome 156, command line (Mac) | ~500 ms per document | | ~520 ms |

### Scaling (x86-64 under Rosetta on the Mac, about as fast as the server)

| Lines (pages) | PlutoBook | fullbleed | fulgur | ironpress |
|---|---|---|---|---|
| 0 (1) | 19.6 ms | 14.0 ms | 29.5 ms | 22.9 ms |
| 30 (3) | 31.3 ms | 54.2 ms | 62.5 ms | 113.7 ms |
| 150 (9–10) | 51.0 ms | 401.1 ms | 153.7 ms | 482.3 ms |
| 300 (18–19) | 73.1 ms | 1,447.9 ms | 291.3 ms | 992.3 ms |

### What the fixed cost per document consists of (invoice without lines)

| Engine | Total | Cause | Without the cause |
|---|---|---|---|
| PlutoBook | 19.8 ms | reloading the `@font-face` fonts for every document | 2.4 ms |
| fullbleed | 13.5 ms | embedding the font (~12 ms) | – |
| fulgur | 30.7 ms | second pass for margin boxes with page numbers | 7.4 ms |

### Modern CSS (24 features used by Tailwind v4, `tests/corpus/modern-css.html`)

| Engine | Supported | Notes |
|---|---|---|
| Chrome | 24 | reference |
| ironpress | ~21 | the table layout of the test page falls apart |
| fullbleed | 18 | no nesting, `inset`, `aspect-ratio`, transforms, shadows or `min()` with percentages |
| fulgur | 15 | wrong colors for `oklch()`, `oklab()` and `color-mix()`; no `:has()` or `@property` |
| PlutoBook | 7 | no CSS Color 4 colors, `@layer`, nesting, grid, `calc()` with percentages, `@property`, multiple backgrounds, `aspect-ratio`, individual transforms or shadows |
