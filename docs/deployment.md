# Deployment

pdfblaze needs its `pdfblaze` binary on every machine that renders PDFs. It is one file without
dependencies; this page covers builds, servers and processes where installing and running it
needs a thought.

## Install the binary in CI and Docker builds

Each [GitHub release](https://github.com/sundarshahi/pdfblaze/releases) has the binary for every
platform, `pdfblaze-<target>`, with the SHA-256 of each in `SHA256SUMS`. A build downloads the one
for the platform it builds for, checks it against `SHA256SUMS` and installs it:

```sh
gh release download v1.4.0 -R sundarshahi/pdfblaze -p pdfblaze-x86_64-unknown-linux-gnu -p SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
install -m 755 pdfblaze-x86_64-unknown-linux-gnu /usr/local/bin/pdfblaze
```

Pin the release, so that a build gets the binary it was tested with, and keep the downloaded
files in the build's cache if it runs often.

### Docker

Install the binary in the image that runs it. The binary must match that image's platform: its
architecture, and glibc or musl ([Alpine](#alpine-and-other-musl-systems)).

```dockerfile
FROM debian:bookworm-slim

ARG PDFBLAZE=https://github.com/sundarshahi/pdfblaze/releases/download/v1.4.0
ADD $PDFBLAZE/pdfblaze-x86_64-unknown-linux-gnu $PDFBLAZE/SHA256SUMS /tmp/pdfblaze/
RUN cd /tmp/pdfblaze \
 && sha256sum --check --ignore-missing SHA256SUMS \
 && install -m 755 pdfblaze-x86_64-unknown-linux-gnu /usr/local/bin/pdfblaze \
 && rm -r /tmp/pdfblaze
```

## Alpine and other musl systems

Linux with musl has binaries of its own (`x86_64-unknown-linux-musl`,
`aarch64-unknown-linux-musl`), linked statically; use them in Alpine images. The glibc
binaries are linked against glibc 2.17, so they run on every maintained glibc distribution.

The binary needs no system libraries and no installed fonts. With `--system-fonts`, it reads
the font directories that fontconfig's configuration lists, else `/usr/share/fonts`,
`/usr/local/share/fonts` and `~/.local/share/fonts`; install the font packages you want there
(see [fonts.md](fonts.md)).

## Servers without access to GitHub

Put the files of the release somewhere the server can reach, under their names in the release,
`pdfblaze-<target>`, together with `SHA256SUMS`:

```text
pdfblaze-x86_64-unknown-linux-gnu
pdfblaze-aarch64-unknown-linux-gnu
pdfblaze-x86_64-unknown-linux-musl
pdfblaze-aarch64-unknown-linux-musl
pdfblaze-x86_64-apple-darwin
pdfblaze-aarch64-apple-darwin
pdfblaze-x86_64-pc-windows-msvc.exe
pdfblaze-x86_64-unknown-freebsd
SHA256SUMS
```

Check the binary against `SHA256SUMS` where you install it, whatever its source
([verify the binary](#verify-the-binary)).

## Use a binary of your own

A binary built from source works as a released one:

```sh
cargo build --release -p pdfblaze-cli
target/release/pdfblaze --version
```

A program that speaks the [worker protocol](protocol.md) should run the binary of the release it
was written for. A binary of another protocol is not compatible; one of another release with the
same protocol works, but ignores options newer than itself. The worker's `H` frame names both
([protocol.md](protocol.md#versions)).

## Windows

- The binary is `pdfblaze.exe` for x64; Windows on ARM is not supported.
- A running binary is locked. Stop the processes that run it (workers) before you replace it.

## FreeBSD

- The binary is `pdfblaze-x86_64-unknown-freebsd`, for amd64, built on FreeBSD 14 and tested on 14 and 15. It
  prints the same PDF as the other platforms. FreeBSD on arm64 and the other BSDs have no binary:
  build one from source (`cargo build --release -p pdfblaze-cli`).
- There is no [sandbox](cli.md#sandbox): the binary renders with the rights of the user that runs it,
  so give documents a root of assets only ([below](#untrusted-documents)). `--memory-limit` and
  `--cpu-limit` are only supported on Linux; limit the process with the system's means instead,
  such as `limits(1)` or `rctl(8)`.
- The worker reports the largest resident size it has had (`maxRss`), as on macOS
  ([restart workers](#restart-workers)).
- The binary needs no installed fonts. With `--system-fonts` it reads the directories that
  fontconfig's configuration in `/usr/local/etc/fonts` lists, else `/usr/local/share/fonts`
  and the other directories of Linux ([fonts.md](fonts.md#use-the-fonts-installed-on-the-system)).

## Worker processes

`pdfblaze render` starts a new process for every document, which loads its fonts first. A program
that renders many documents starts `pdfblaze worker` once instead and talks to it through pipes
([protocol.md](protocol.md)). The worker keeps fonts and caches warm and renders one document
after another until its input closes. HTML, fonts and PDFs travel through the pipes as they are,
of any size.

One worker renders one document at a time; to render documents side by side, start a worker for
each. When a worker exits, start a new one for the next document; it gets the fonts again that
the caller added (`F`, [protocol.md](protocol.md#fonts)).

### Restart workers

A worker that has rendered a large document keeps much of the memory it needed: not in caches,
but in the allocator, which holds freed memory for later rather than handing it back to the
system. After a 100-page invoice, a worker on macOS keeps about 47 MB at rest, and more after many
of them ([bench/README.md](https://github.com/sundarshahi/pdfblaze/blob/main/bench/README.md#memory-a-worker-keeps)).
glibc's allocator on Linux keeps freed memory in its arenas too, but there the worker hands it
back after each document (`malloc_trim`): after 100-page invoices it keeps about 20 MB instead
of 60 to 125 MB. `PDFBLAZE_MALLOC_TRIM=0` in the worker's environment turns that off; musl, as in
Alpine, gives freed memory back by itself. On macOS, `MallocSpaceEfficient=1` or
`MallocLargeCache=0` in the worker's environment keep a
worker at 5 to 12 MB at rest after 21 large invoices instead of about 120 MB, but render them
up to a fifth slower; pdfblaze sets neither. Where one worker lives for hours, the caller can
replace it with a new one, which starts small: close the worker's input after a number of
documents, or after a document whose answer reports more resident memory than it should keep,
and start a new one for the next document. The start of a process costs 3 to 4 ms once.

`rss` and `maxRss` in the worker's answers are its resident size ([protocol.md](protocol.md#rendering)):
`rss` its size after the document, on Linux only; `maxRss` the largest it has been since it
started, on Linux, macOS and FreeBSD. The resident size counts the binary's own pages too,
about 20 MB; a limit below what one document needs replaces the worker after every document.
On Windows the worker does not report its memory; replace it after a number of documents.

## Speed and memory

Rendering times of invoices on an Apple M3, once the worker runs, unless noted:

| Document | Time |
|---|---|
| One-page invoice, tagged | about 1.5 ms |
| Ten-page invoice, tagged | about 12 ms |
| First document of a process, including the start of the worker | about 8 ms |

On an Apple M2 Pro, `pdfblaze render` of the repository's corpus invoices peaks at about 22 MB of resident memory
for the one-page invoice and 34 MB for the ten-page invoice. The macOS binary itself is about 25 MB
on disk. Large images, many fonts and long documents need more.

Every `pdfblaze render` pays the start of a process; a worker kept running pays it once.

## Threads

The binary compresses the PDF on two threads of its own while it draws the pages, which makes
large documents a few percent faster. `RAYON_NUM_THREADS` sets how many there are:

```sh
RAYON_NUM_THREADS=1 pdfblaze worker
```

More than two gain nothing. With many workers side by side on few cores, one thread each saves
processor time. The worker inherits the environment of the process that starts it.

## Timeouts

Each document can have a time limit inside the worker: `--time-limit` for every document, or
`timeLimit` in a request. A document that takes longer ends with an error (`limit.time`), and the
worker goes on with the next one ([cli.md](cli.md#limits)). Parts that the engine cannot
interrupt (parsing the markup, compressing the PDF) finish first, so a caller should still wait
for each answer only so long, and stop a worker that does not answer and start a new one. For web
requests, keep both below the limits of your web server, or render long documents in a
background job.

## Untrusted documents

pdfblaze is meant to render HTML, CSS, fonts and images from people you do not trust;
[SECURITY.md](../SECURITY.md#threat-model) says what it promises and what remains. In short:

- **Use a root of assets only.** A document can read every file inside its base directory or
  root and show it in the PDF. Point them at a directory of templates, styles, images and fonts,
  never at the project root, `storage` or a directory with `.env`.
- **Keep the sandbox on.** On Linux the worker renders in a [sandbox](cli.md#sandbox) without
  network, programs or writing files. The worker's `H` frame says whether it is in force (`on`,
  `partial` where the kernel lacks Landlock or seccomp, `off` elsewhere;
  [protocol.md](protocol.md#messages)). In containers,
  Docker's and Podman's default seccomp profiles allow what the sandbox needs.
- **Limit memory and time.** Each document has a memory budget (2048 MiB unless
  `--memory-budget` or `memoryBudget` says otherwise) and, once you set one, a time limit
  (`--time-limit`, `timeLimit`); a document that exceeds one ends with an error and the worker
  goes on ([cli.md](cli.md#limits)). Set the
  budget to what your workers can spare, and still give the worker a memory limit of the system
  (a container's, or `--memory-limit`) above it: the budget is
  an estimate of the large parts, not the process's memory. A worker that is ended for its
  memory is replaced with the next document.

## Verify the binary

A binary you install, from the release or a mirror, can be checked against the release's
`SHA256SUMS` and the attestation GitHub keeps of its build:

```sh
gh attestation verify pdfblaze-x86_64-unknown-linux-gnu --repo sundarshahi/pdfblaze
```

Each release also has an SBOM of every binary (`pdfblaze-<target>.cdx.json`, CycloneDX) for
scanners such as Grype or Dependency-Track. [SECURITY.md](../SECURITY.md#verify-a-binary)
describes the checks.

## Reproducible PDFs

The same document gives the same bytes when:

- the creation date is fixed with `--created` (`created` in a request, `created()` in Rust; the
  current time otherwise),
- the fonts are the same, which they are with fonts from `@font-face`, font directories and the
  built-in fonts, and not necessarily with `--system-fonts`,
- the binary is the same release.

```sh
pdfblaze render invoice.html -o invoice.pdf --created 2026-11-02T12:00:00Z
```

Every platform prints the same PDF from the same input, so a PDF made on a Mac matches the one
made on a Linux server.
