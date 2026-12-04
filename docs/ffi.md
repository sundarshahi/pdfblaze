# C library (experimental)

`crates/pdfblaze-ffi` builds pdfblaze as a C library: a shared library (`libpdfblaze_ffi.so`,
`libpdfblaze_ffi.dylib`, `pdfblaze_ffi.dll`) and a static one, with the header
[`pdfblaze.h`](https://github.com/sundarshahi/pdfblaze/blob/main/crates/pdfblaze-ffi/include/pdfblaze.h). It renders
documents in the caller's process, for languages that call C through FFI, instead of the
[worker process](protocol.md).

**Experimental.** The library is not part of the [stable API](stability.md): its functions and
options may change in any release, also a minor or a patch release, and `pdfblaze_abi()` returns 0
while that is so. The [command line](cli.md) and its [worker](protocol.md) stay the supported
way to run pdfblaze from another language, and once the worker runs, the library is not faster
([Speed](#speed)). Why the library is experimental, and what it leaves out, is in
[ADR 8](adr/0008-c-library-experimental.md).

## Get it

Each [release](https://github.com/sundarshahi/pdfblaze/releases) since 1.0.0 has the library as
`pdfblaze-ffi-<target>.tar.gz` for Linux (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`,
glibc 2.17 or newer), macOS (`x86_64-apple-darwin`, `aarch64-apple-darwin`) and Windows
(`x86_64-pc-windows-msvc`), with the header `pdfblaze.h` and the licenses. Its SHA-256 is in
`SHA256SUMS`, and `gh attestation verify pdfblaze-ffi-<target>.tar.gz --repo sundarshahi/pdfblaze` checks
that the release workflow built it. There is none for musl (Alpine): build it there.

To build it yourself, from a checkout of the release:

```sh
cargo build --release -p pdfblaze-ffi
```

This needs Rust 1.97 or newer and writes `target/release/libpdfblaze_ffi.so` (`.dylib` on macOS,
`pdfblaze_ffi.dll` with `pdfblaze_ffi.dll.lib` on Windows) and the static `libpdfblaze_ffi.a`
(`pdfblaze_ffi.lib`). On musl, build the shared library with
`RUSTFLAGS="-C target-feature=-crt-static"`. The header is `crates/pdfblaze-ffi/include/pdfblaze.h`.

## Render a document

A document is the render request of the [worker protocol](protocol.md#rendering): the JSON header
of `R`, with `blobs` for the lengths of its data blocks, and the data blocks one after another.
The answer is the header of `P` or `E` as JSON, and the PDF. So the options are those of the
protocol, with the same names and defaults.

```c
#include <stdio.h>
#include <string.h>
#include "pdfblaze.h"

int main(void) {
    char *error = NULL;
    PdfblazeEngine *engine = pdfblaze_engine_new(NULL, 0, &error);   /* the default options */
    if (engine == NULL) {
        fprintf(stderr, "%s\n", error);
        pdfblaze_string_free(error);
        return 1;
    }
    const char *html = "<h1>Rechnung</h1>";
    char request[256];
    snprintf(request, sizeof request,
             "{\"id\":1,\"html\":0,\"base\":\"/app/templates\",\"blobs\":[%zu]}", strlen(html));
    PdfblazeResult *result = pdfblaze_render(engine, request, strlen(request), html, strlen(html));
    size_t length;
    if (pdfblaze_result_ok(result)) {
        const uint8_t *pdf = pdfblaze_result_pdf(result, &length);
        FILE *file = fopen("invoice.pdf", "wb");
        fwrite(pdf, 1, length, file);
        fclose(file);
    } else {
        /* {"id":1,"message":"…","diagnostics":[…]} */
        fprintf(stderr, "%s\n", pdfblaze_result_header(result, &length));
    }
    pdfblaze_result_free(result);
    pdfblaze_engine_free(engine);
    return 0;
}
```

Link it with `-lpdfblaze_ffi`. An engine keeps its fonts and caches for every document, as a worker
does, so make one and keep it. It may render documents on several threads at once.

| Function | Does |
|---|---|
| `pdfblaze_version()` | The version of pdfblaze, such as `1.0.0` |
| `pdfblaze_abi()` | The version of this interface: 0 while it is experimental |
| `pdfblaze_protocol()` | The worker protocol whose requests it takes: 1 |
| `pdfblaze_engine_new(options, len, &error)` | A new engine, or NULL and a message in `error` |
| `pdfblaze_engine_free(engine)` | Ends an engine that renders nothing at the time |
| `pdfblaze_render(engine, request, len, data, len)` | Renders a request; never NULL |
| `pdfblaze_result_ok(result)` | 1 for a PDF, 0 for an error |
| `pdfblaze_result_header(result, &len)` | The header of `P` or `E`: JSON, ending with NUL |
| `pdfblaze_result_pdf(result, &len)` | The PDF, or NULL for an error |
| `pdfblaze_result_free(result)` | Gives the answer back, with its header and PDF |
| `pdfblaze_string_free(error)` | Gives a message of `pdfblaze_engine_new` back |

Every function checks its pointers for NULL and catches panics, which come back as errors
(`internal error: …`); none of them ends the process on bad input. Memory the library hands out
is given back with the function for it, never with `free()`.

### Options of the engine

`pdfblaze_engine_new` takes JSON with the options of [`pdfblaze worker`](cli.md#the-worker), or NULL
for the defaults. An option it does not know is refused, so that a misspelt one does not go
unnoticed.

| Option | Default | Description |
|---|---|---|
| `fontDirs` | none | Directories with font files |
| `systemFonts` | `false` | Use the fonts installed on the machine too |
| `locale` | none | The language of the texts of form controls, such as `"de-DE"` |
| `sansSerif`, `serif`, `monospace` | none | The families of the generic families |
| `memoryBudget` | 2 GiB | The [memory budget](cli.md#limits) of each document in bytes, unless a request sets its own; `0` for none |
| `timeLimit` | none | The [time limit](cli.md#limits) of each document in milliseconds, unless a request sets its own; `0` for none |

### What the library leaves out

The library asks its caller nothing while it renders. A request with `ask: true`, or with a
`signature` that has `certificates`, `timestamp` or `revocation`, is answered with an error
(`` `ask` needs a caller that answers questions, and there is none ``); `askMany` alone has no
effect. Resources come from the
request's `resources`, as `data:` URLs or as files of `base` and `root`; signatures with a PKCS#12
file work. The answer has no `rss` and `maxRss`: the memory is that of your own process.

## Next to the worker

What the [worker process](protocol.md) gives that a library in your process
cannot:

- **A crash ends only the worker.** A bug that ends the process (a stack overflow, running out
  of memory, a fault in a dependency's unsafe code) ends your program with the library; with
  the worker, the worker's output ends, and the caller starts a new one for the next document.
  Panics are caught in both.
- **The [sandbox](cli.md#sandbox).** On Linux, the worker gives up the network, other programs
  and files it does not need. A library cannot do that to the process that loads it.
- **Memory back after large documents.** The worker hands freed memory back to the system after
  each document on Linux, and a caller can replace a worker that has grown, which reports its
  memory with every answer (`rss`, `maxRss`). In-process, freed memory stays with your process's
  allocator until the process ends.
- **Limits of the process.** `--memory-limit` and `--cpu-limit` end a worker, not your process.
  The memory budget and the time limit of each document work in both.
- **One binary, one version.** A worker names its protocol and version in its `H` frame,
  which a client checks ([protocol.md](protocol.md#versions)). The library is whatever file you
  load: compare `pdfblaze_version()` with what you expect.

The library starts the same threads as a worker, with the first document: one that renders (more
while several of your threads render at once, up to one per processor) and two that compress the
PDF, unless `RAYON_NUM_THREADS` says otherwise.

## Speed

Once a worker runs, the process, the pipe and the copies of the request and the PDF cost little
beside the render: a small C program with the library rendered the 100-page invoice of
`tools/gen.py` within the noise of `pdfblaze render`. What the library saves is the start of the
worker, which a program pays for each new worker: on an Apple M2 Pro, `pdfblaze worker` is ready
after about 3.3 ms ([bench/README.md](https://github.com/sundarshahi/pdfblaze/blob/main/bench/README.md#budgets)).
Where a worker is started once and renders many documents, the library gains nothing.
