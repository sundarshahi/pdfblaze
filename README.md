<h1 align="center">pdfblaze</h1>

<p align="center">
  <strong>HTML and CSS to PDF, the way Chrome prints it, without Chrome.</strong><br>
  Invoices, quotes, receipts and reports from one small Rust binary: no browser, no Node, no network.
</p>

<p align="center">
  <a href="https://github.com/sundarshahi/pdfblaze/actions/workflows/ci.yml"><img src="https://github.com/sundarshahi/pdfblaze/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://github.com/sundarshahi/pdfblaze/releases/latest"><img src="https://img.shields.io/github/v/release/sundarshahi/pdfblaze?label=release" alt="Latest release"></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue" alt="License: MIT or Apache-2.0"></a>
</p>

<p align="center">
  <a href="https://github.com/sundarshahi/pdfblaze/blob/main/docs/getting-started.md"><strong>Getting started</strong></a> ·
  <a href="https://github.com/sundarshahi/pdfblaze/blob/main/docs/server.md"><strong>Use it on a server</strong></a> ·
  <a href="https://github.com/sundarshahi/pdfblaze/tree/main/docs">Documentation</a> ·
  <a href="https://github.com/sundarshahi/pdfblaze/blob/main/docs/css.md">CSS reference</a> ·
  <a href="https://github.com/sundarshahi/pdfblaze/releases">Download</a>
</p>

```sh
pdfblaze render invoice.html -o invoice.pdf
```

## Why pdfblaze

Printing PDFs usually means running a headless Chrome next to your application, or an engine
that stops at CSS 2, without flex or grid. pdfblaze is a native engine written in Rust that lays out modern
CSS the way Chrome prints it, in one file you copy onto the server.

| Quote template | pdfblaze | WeasyPrint |
|---|---|---|
| One page | **19–24 ms**, 26–27 MiB | 0.8–1.3 s, 78–83 MiB |
| 500 rows, 31 pages | **0.09 s**, 42 MiB | 6.5–7.9 s, 141 MiB |
| 2,000 rows, 119 pages | **0.3 s**, 84 MiB | – |

<sub>Real quote and invoice templates in English, Arabic (right to left) and Hindi; a new process
per document, peak resident memory, Apple silicon. A running worker prints a one-page invoice in
about 1.5 ms.</sub>

- **Simple:** one binary for Linux (x64 and arm64, glibc or musl, so Alpine too), macOS (Intel
  and Apple silicon), Windows x64 and FreeBSD x64. Every platform prints the same PDF, byte for
  byte.
- **Faithful:** flex, grid, Tailwind v4, custom properties and `:has()` render as in Chrome; page
  breaks, running headers, "page 2 of 5" and repeated table headers work the way print CSS
  specifies them.
- **Standards:** PDF/A-1b to PDF/A-4, ZUGFeRD/Factur-X e-invoices, accessible PDF (PDF/UA),
  passwords and digital signatures, built in.
- **Safe:** no network access, no files outside the directory you allow, no scripts, and a sandbox
  on Linux; the engine has no `unsafe` code of its own (the command line has one call of glibc's
  `malloc_trim`).

> **Status:** stable since 1.0. Only a major release changes the API;
> [Stability](https://github.com/sundarshahi/pdfblaze/blob/main/docs/stability.md) says what is
> covered and how deprecations work. Design decisions are recorded in
> [docs/adr](https://github.com/sundarshahi/pdfblaze/tree/main/docs/adr).

## Quick start

**1. Install** the binary for your platform from the
[releases](https://github.com/sundarshahi/pdfblaze/releases), checked against `SHA256SUMS`:

```sh
gh release download v1.4.2 -R sundarshahi/pdfblaze -p pdfblaze-x86_64-unknown-linux-gnu -p SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
sudo install -m 755 pdfblaze-x86_64-unknown-linux-gnu /usr/local/bin/pdfblaze
```

**2. Write** the document as HTML and CSS, with the page set up in CSS:

```html
<!doctype html>
<html lang="en">
<title>Invoice 2026-0042</title>
<style>
  @page { size: A4; margin: 20mm; @bottom-right { content: "Page " counter(page) " of " counter(pages) } }
</style>
<h1>Invoice 2026-0042</h1>
```

**3. Render** it:

```sh
pdfblaze render invoice.html -o invoice.pdf
```

[Getting started](https://github.com/sundarshahi/pdfblaze/blob/main/docs/getting-started.md) walks
through images, fonts and the first PDF from code.

## Use it from your application

pdfblaze is a program your application starts, not a service to run: HTML goes in on standard
input, the PDF comes out on standard output. From Ruby:

```ruby
pdf, errors, status = Open3.capture3("pdfblaze", "render", "-", "-o", "-",
                                     stdin_data: html, binmode: true, chdir: "app/pdf")
```

For a web application, keep a few `pdfblaze worker` processes running and send them documents
through their pipes; ready clients for [Ruby](examples/worker.rb) and
[Python](examples/worker.py) are one file each.
[Use it on a server](https://github.com/sundarshahi/pdfblaze/blob/main/docs/server.md) covers
installing on Linux and in Docker, Rails, Django, Node and Go, a pool of workers, limits and a
checklist before going live.

More of the command line:

```sh
pdfblaze render invoice.html -o invoice.pdf --root resources --font-dir resources/fonts \
  --pdfa 3b --factur-x invoice.xml                      # ZUGFeRD / Factur-X e-invoice
pdfblaze render letter.html -o letter.pdf --accessible   # PDF/UA-1
pdfblaze merge invoice.pdf terms.pdf -o batch.pdf
```

CSS that was ignored and resources that are missing are reported on standard error with their
position; `--strict` fails on them. Page size, margins, headers and footers come from `@page`
rules in the document, the PDF's title from `<title>` and its language from `<html lang>`, as in
a browser.

## Compared with other renderers

| | pdfblaze | Chrome (Browsershot, Gotenberg) | WeasyPrint | Dompdf | mPDF |
|---|:-:|:-:|:-:|:-:|:-:|
| Installs with | one binary | Node, Puppeteer and Chrome, or a service | Python and Pango | Composer | Composer |
| Licence | MIT or Apache-2.0 | MIT, BSD | BSD-3-Clause | LGPL-2.1 | GPL-2.0 |
| Flexbox, grid | ✓ | ✓ | ✓¹ | – | – |
| Headers and footers in `@page` margin boxes, "page 2 of 5" | ✓ | ✓ | ✓ | –² | –² |
| HTML in headers and footers (`position: running()`), `string-set` | ✓ | – | ✓ | – | – |
| Table of contents with page numbers (`target-counter()`) | ✓ | – | ✓ | – | –² |
| Table headers repeated on every page | ✓ | ✓ | ✓ | ✓ | ✓ |
| Hyphenation (`hyphens: auto`) | ✓ | ✓ | ✓ | – | ✓ |
| Footnotes (`float: footnote`) | ✓ | – | ✓ | – | – |
| JavaScript | –³ | ✓ | – | – | – |
| Bookmarks (PDF outline) | ✓ | with an option | ✓ | – | –² |
| Tagged PDF, PDF/UA | ✓ | tagged only | with an option | – | – |
| PDF/A | 1b, 2b, 2u, 2a, 3b, 3u, 3a, 4, 4e, 4f | – | ✓ | – | 1b, 3b |
| ZUGFeRD / Factur-X | built in | – | by hand | – | by hand |
| Same PDF on Linux, macOS and Windows | ✓ | depends on the fonts installed | depends on the fonts installed | ✓ | ✓ |

¹ WeasyPrint passes the simple cases tested here; its documentation calls flex layout partly
supported. ² mPDF has headers, footers, bookmarks and tables of contents through its own tags
(`<htmlpageheader>`, `<bookmark>`, `<tocpagebreak>`), Dompdf page numbers through a PHP callback,
not through CSS. ³ pdfblaze runs no scripts on purpose, so that a template cannot reach the network
or the server; draw charts on the server instead, as inline SVG or images (with any chart
library).

The CSS rows were checked by rendering small test documents with every engine; the other rows
follow each project's documentation. Snappy and laravel-snappy use wkhtmltopdf, whose
repository was archived in 2023 and whose WebKit dates from 2012; it is not measured.

## What it renders

- **CSS:** the cascade with layers, nesting, `:has()`, custom properties, `@property` and `calc()`, and the presentational attributes of HTML (`width`, `align`, `bgcolor`, `cellpadding` …); colors of CSS Color 4 and 5; block, inline, float, flex (with wrapping), grid and multi-column layout (with spanning elements); tables with spans and collapsing borders; positioning and stacking; images and inline SVG, with `object-fit`; backgrounds, gradients (with `in <color space>` interpolation), shadows, transforms; lists and counters; `@font-face` with TTF, OTF, WOFF and WOFF2, variable fonts and `unicode-range`; OpenType features through `font-variant` (with made-up small capitals) and `font-feature-settings`; line breaking as in Chrome, with `overflow-wrap`, `word-break` and hyphenation with the dictionaries and rules of Chrome on Linux (the same on every system); text decorations with their thickness, offset and styles; `text-overflow: ellipsis`.
- **Pages:** `@page` sizes and margins, `:first`, `:left`, `:right` and named pages, margin boxes with running elements, named strings and page counters; breaks inside paragraphs (with orphans and widows), tables, flex, grid and multi-column containers, headings kept with what follows them, with headers and footers repeated on every page.
- **PDF:** fonts embedded as subsets, vector gradients, links and the document outline, PDF/A-1b, PDF/A-2, PDF/A-3 and PDF/A-4, attachments, ZUGFeRD/Factur-X invoices with the XMP metadata they need, photos as JPEGs of a quality you choose (`--image-quality`), finished PDFs merged into one for printing (`pdfblaze merge`), and signed as they are, as an incremental update (`pdfblaze sign`). veraPDF and Mustang check the output (`tools/validate.sh`).
- **Accessibility:** tagged by default, with the structure of the document (headings, paragraphs, lists, data tables, images with their alternative text, links) in reading order, headers, footers and decoration marked as artifacts; PDF/UA-1, also together with PDF/A-2a, PDF/A-3a or a Factur-X invoice.
- **Frames:** an `<iframe>` (its `srcdoc`, else its `src`), and an `<object>` or `<embed>` whose resource is an HTML document, shows that document as Chrome prints it: laid out on a viewport as large as the frame's content box (which its media queries and viewport units see; its media type is still `print`), not paginated, cut off at the frame's edges, on a transparent canvas, with its own style sheets, fonts and images; text files and images show as Chrome's documents for them, and `frame-sizing: content-height` makes a frame as tall as a document that allows it (`<meta name=responsive-embedded-sizing>`). A frame's document loads like any other resource (a `data:` URL, the resources handed over, the caller's loader, a file inside the root), its relative URLs resolving against its own URL; scripts do not run. Frames nest at most 8 deep, and one render lays out at most 256 documents in frames with 8 MiB of markup together, so that frames that include themselves end.
- **Diagnostics:** CSS that is ignored and resources that are missing are reported with their source position.
- **Extensions** where CSS has no way, prefixed with `-pdfblaze-`: carry-over rows with the running total where a table breaks (*Übertrag*), see [Extensions](https://github.com/sundarshahi/pdfblaze/blob/main/docs/extensions.md).

## Fonts and languages

Fonts come from `@font-face` rules and from the font directories you configure. pdfblaze brings Inter
in regular and bold for text that no other font covers, so it also renders without fonts of its
own. Inter is then also what `serif` and text without a `font-family` get, as pdfblaze has no serif
font; with fonts of yours, it is the first of them, unless `--serif`, `--sans-serif` and
`--monospace` name the families ([fonts](https://github.com/sundarshahi/pdfblaze/blob/main/docs/fonts.md#set-the-generic-families)).

With `--system-fonts` (`add_system_fonts()` in Rust) the fonts
installed on the machine serve too, found as Chrome finds them: on macOS in `/System/Library/Fonts`,
`/Library/Fonts` and `~/Library/Fonts`, on Linux through fontconfig, on Windows in `%WINDIR%\Fonts`
and the user's fonts. Families that documents name then come from the system, the generic families
are those of Chrome on macOS (Times, Helvetica, Menlo, San Francisco for `system-ui`, Apple Chancery,
Papyrus; Hiragino, PingFang or Apple SD Gothic Neo by the `lang` of the text), and characters that
the document's fonts lack fall back as in Chrome (to PingFang or Songti for Chinese, Hiragino for
Japanese, Geeza Pro for Arabic, Zapf Dingbats or Apple Symbols for symbols …). Configured fonts and
`@font-face` still come first for their families. Fonts are only indexed at start and read when a
document uses them. It is off by default, so that a document prints the same on every machine.

Form controls show texts of their own: the labels of submit and reset buttons, "Choose File" and "No
file chosen", the placeholders and formats of date and time fields (`mm/dd/yyyy`, 12-hour time),
the decimal separator of number fields, the "Details" of a `<details>` without summary. Chrome writes
these in the language of its user interface; pdfblaze writes them as Chrome does in the language of the
control instead, which Chrome itself does not do: its `lang` (inherited, as `<html lang="de">`), else
`--locale` (`de-DE`), else American English. pdfblaze has
Chrome's texts and formats for English (`en-US`, `en-GB`), German, French, Spanish, Italian, Dutch,
Portuguese (`pt-BR`, `pt-PT`) and Polish. Text without `lang` is shaped in that language too, as
Chrome shapes it in the language of its user interface (a font's forms for the language apply: EB
Garamond sets no `fi` ligature in German).

## How it works

`pdfblaze render` renders one document per process. `pdfblaze worker` keeps running and renders
one document after another for a program that talks to it through pipes
([worker protocol](https://github.com/sundarshahi/pdfblaze/blob/main/docs/protocol.md)), with its fonts loaded and caches warm. HTML, fonts and
PDFs travel through the pipes as they are.

The binary compresses the PDF on two threads of its own while it draws the pages, which makes large
documents a few percent faster; `RAYON_NUM_THREADS` sets how many there are.

## As a Rust library

The engine is also a Rust crate, which renders inside your program without a separate process
([Rust library](https://github.com/sundarshahi/pdfblaze/blob/main/docs/rust.md)):

```rust
let mut engine = pdfblaze::Engine::new();
engine.add_font_dir("fonts")?;
let output = engine.render(&pdfblaze::Document::html(html).base_directory("assets"))?;
std::fs::write("invoice.pdf", output.pdf)?;
```

`engine.add_system_fonts()` and `engine.set_locale(...)` match `--system-fonts` and `--locale`. The Cargo
feature `parallel` (on by default) brings the compression threads: built without it
(`--no-default-features`), pdfblaze writes each document on one thread, and the Rust library
compresses on rayon's global pool.

An experimental [C library](https://github.com/sundarshahi/pdfblaze/blob/main/docs/ffi.md) renders in-process from C and other languages
with a C FFI.

## Layout of the repository

| Path | Contents |
|---|---|
| `crates/pdfblaze-dom` | Arena DOM, HTML parsing (html5ever) |
| `crates/pdfblaze-css` | CSS parsing (lightningcss), selector matching, rule index |
| `crates/pdfblaze-style` | Cascade and computed values |
| `crates/pdfblaze-text` | Fonts, shaping (harfrust), line breaking |
| `crates/pdfblaze-layout` | Box tree, layout, fragmentation, paged media |
| `crates/pdfblaze-paint` | Display lists |
| `crates/pdfblaze-pdf` | PDF output (krilla) |
| `crates/pdfblaze` | Public Rust API |
| `crates/pdfblaze-cli` | The `pdfblaze` binary |
| `crates/pdfblaze-ffi` | The experimental C library |
| `crates/pdfblaze-testkit` | Reference tests, image comparison, benchmarks |
| `crates/pdfblaze-invariants` | Checks of what holds for every layout, for the tests and the fuzzer |
| `docs` | The [documentation](https://github.com/sundarshahi/pdfblaze/tree/main/docs) |
| `docs/adr` | Architecture decision records |
| `docs/protocol.md` | The worker protocol between the binary and its callers |
| `docs/releasing.md` | How a release reaches GitHub |
| `examples` | Clients of the worker for Ruby and Python, one file each |
| `tests/corpus` | Test documents |
| `bench` | Benchmarks against other engines |
| `tools` | Scripts for references and comparisons |
| `xtask` | `cargo xtask check-docs`, the check of `docs/nav.yml` and the links of the documentation |

## Development

```sh
cargo build --release
cargo test
cargo clippy --all-targets
cargo run -p pdfblaze-cli -- render tests/corpus/invoice/invoice-3.html -o /tmp/invoice.pdf
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

The built-in font Inter is licensed under the [SIL Open Font License 1.1](crates/pdfblaze-text/fonts/Inter-LICENSE.txt).

The predefined counter styles and the algorithms of the complex ones, the marks of form controls,
the distribution of the height of cells spanning table rows and the spacing of East Asian punctuation and text follow Chromium and are licensed under its [BSD license](crates/pdfblaze-layout/CHROMIUM-LICENSE). The
geometry of `shape-outside` follows Blink's shapes, licensed under [Adobe's BSD license](crates/pdfblaze-layout/ADOBE-SHAPES-LICENSE). The vertical orientation of
characters and their classes for the spacing of East Asian text are taken from the Unicode Character Database, licensed under the [Unicode License V3](crates/pdfblaze-layout/UNICODE-LICENSE). The glyph outlines of
Apple's `hvgl` table (PingFang on macOS) are read as HarfBuzz reads them, under its ["Old MIT" license](crates/pdfblaze-text/HARFBUZZ-LICENSE).
The hyphenation dictionaries are Chromium's, each under the license listed in
[crates/pdfblaze-text/hyphenation/LICENSE.txt](crates/pdfblaze-text/hyphenation/LICENSE.txt). The user
agent style sheet follows the rendering section of the HTML Standard (WHATWG, BSD 3-Clause for
portions in source code).

[THIRD-PARTY-NOTICES](THIRD-PARTY-NOTICES) collects all of these with the licenses of the Rust
crates the binary is built from (`tools/notices.sh`); it comes with every release.
