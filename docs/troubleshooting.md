# Troubleshooting

## The binary

### An unsupported platform

Releases have binaries for Linux (x64, arm64, glibc and musl), macOS (x64, arm64), Windows (x64)
and FreeBSD (x64). Other platforms, such as OpenBSD, NetBSD or FreeBSD on arm64, need a binary
built from source: `cargo build --release -p pdfblaze-cli` writes it to `target/release/pdfblaze`.

### Another protocol

The worker names the protocol it speaks in its `H` frame. A client written for protocol 1 that
gets another protocol has a binary of another major release; it should stop and say so
([protocol.md](protocol.md#versions)). Use the binary of the release the client was written for.

### Another release

A binary of another release that speaks the same protocol renders, but ignores fields of a
request that came after its release (such as the Factur-X `version` before 0.2.0) without an
error, and may lay out differently. Compare the `version` of `H` with the release your client was
written for, and warn when they differ; [protocol.md](protocol.md#versions) lists the release that
added each field.

What the answer says shows whether an option took effect: a worker older than encryption answers
without `encrypted: true`, and a caller that asked for a password must not use that PDF. A binary
older than merging (1.2.0) or signing finished PDFs (1.4.0) answers `M` or `G` with an `E` without
`id`, and goes on rendering documents. Use the binary of the same release.

## Rendering

### The document exceeded its limits

```text
the document needs more memory than its budget of 2.0 GiB (table cells 1.8 GiB, styles 156 MiB, document tree 15 MiB)
the document took longer than its time limit of 10.0 s
```

The document needed more memory or time than one document may take ([cli.md](cli.md#limits)),
so it was not rendered: the command line ends with exit code 1, the worker answers with an `E`
whose diagnostics hold `limit.memory` or `limit.time` and goes on with the next document, and the
Rust crate returns `Error::MemoryBudget` or `Error::TimeLimit`. The message names what held most
of the memory. Large images count with four bytes a pixel whatever their file size: scale them
down before they go into the document. If the document is expected to be this large or slow,
raise `--memory-budget` or `--time-limit` (`memoryBudget` and `timeLimit` in a worker request,
`Limits` in Rust).

### A font directory cannot be read

```text
Error: reading fonts in /app/resources/fonts
```

A directory given with `--font-dir` does not exist or cannot be read (its permissions). Create
the directory (in a container image too) or leave it out.

### The worker stopped

The worker process ended before it answered. Its error output says why. Common causes:

- A frame that breaks the protocol, which ends the worker with exit code 1
  ([protocol.md](protocol.md#frames)).
- A limit of the process: `--memory-limit` or `--cpu-limit` ([cli.md](cli.md#sandbox)), or the
  kernel's out-of-memory killer. A process ended by a signal has no exit code.

Start a new worker for the next document. If a document makes the worker stop every time, please
report it with the document.

### Strict mode

```text
<style> 1:3:5: warning[css.unknown-property]: unknown property `colr`; the declaration is ignored
resources: warning[resource.not-loaded]: image `logo.png` could not be loaded
Error: 2 diagnostics in strict mode
```

`--strict` fails on every diagnostic, without writing the PDF; the diagnostics are printed before
the error. Fix them, or drop `--strict` for documents whose diagnostics you accept.

### PDF/UA requirements

```text
the document does not meet PDF/UA-1: the document has no title (add a <title>); the document has no language (add `lang` to <html>); the image `logo.png` in line 12 has no alternative text (add `alt`, empty if it is decoration); the first heading, an <h2> in line 14, is not an <h1> (headings start at h1)
```

`--accessible` (`accessible` in a worker request, `accessible()` in Rust) checks what PDF/UA-1
requires of the document and fails with an error that lists everything missing. The diagnostics
found before, such as an image that could not be loaded, come with it: on standard error ahead
of the error, in the `diagnostics` of `E`, in a `Failure` in Rust:

| Problem | Fix |
|---|---|
| the document has no title | `<title>Invoice 2026-0042</title>` |
| the document has no language | `<html lang="en">` |
| the image `…` has no alternative text | `alt="…"`, or `alt=""` for decoration |
| the SVG in line … has no alternative text | a `<title>` or `aria-label` in the `<svg>`, or `aria-hidden="true"` for decoration |
| the formula in line … has no alternative text | `alttext` on `<math>` |
| the first heading … is not an `<h1>` | start with `<h1>` |
| the `<h3>` in line … follows an `<h1>` | headings skip no level: use an `<h2>` |

### PDF/A requirements

```text
the document does not meet PDF/A-2b: PDF/A-2 allows only PDF/A files as attachments; attach `timesheet.csv` to a PDF/A-3 document instead
```

The PDF cannot meet the PDF/A level that was asked for. PDF/A-2 allows only PDF/A files as
attachments; use PDF/A-3 (`--pdfa 3b`) for other files. See [pdf.md](pdf.md). The diagnostics
found before the PDF was refused come with the error, as for PDF/UA.

```text
the document does not meet PDF/A-1b: PDF/A-1 forbids transparency, which the document uses for `opacity` and translucent colors, first on page 1; PDF/A-2b and later allow it
```

PDF/A-1b allows no transparency. Replace what the message names with opaque colors and images,
or write PDF/A-2b, which keeps it (see [pdf.md](pdf.md#pdfa-1b)).

```text
the document does not meet PDF/A-3b: the PDF cannot be encrypted (PDF/A forbids encryption)
```

A password goes with neither `--pdfa` nor `--factur-x` (the message then names Factur-X). Leave
out one of them; see [pdf.md](pdf.md#protect-the-pdf-with-a-password). `--accessible` goes with a
password.

### Encryption without a password

```text
Error: --permissions needs --user-password or --owner-password
```

`--permissions` was given without a password, or only with empty ones: an empty password counts
as none ([cli.md](cli.md#protect-the-pdf-with-a-password)). The worker answers an `encryption`
without a password, or with an unknown permission, with an `E`.

### A password that cannot be used

```text
the PDF could not be written: the user password cannot be used: it contains a character that SASLprep (RFC 4013) does not allow in passwords, such as a control character, a private-use character or a direction mark
```

Passwords are prepared with SASLprep, as PDF 2.0 requires, which refuses control characters
(a tab, a line break), characters of the private use area, direction marks and the like, and
right-to-left letters mixed with left-to-right ones. Choose another password; the message never
shows it. See [pdf.md](pdf.md#protect-the-pdf-with-a-password).

### An unknown PDF/A level

`--pdfa` takes `1b`, `2b`, `2u`, `2a`, `3b`, `3u`, `3a`, `4`, `4e` or `4f`; another value makes
the command line wrong, with exit code 2 ([cli.md](cli.md#exit-codes)). In Rust,
`Conformance::from_level` returns `None` for a name that is not a level.

### A finished PDF cannot be signed

```text
the PDF's cross-reference sections could not be read
```

`pdfblaze sign` (a `G` request, `pdfblaze::sign` in Rust) fails like this when the PDF is no PDF
or damaged, or its cross-reference streams use another filter than Flate. `qpdf in.pdf out.pdf`
writes it anew, which pdfblaze then reads, but only for a PDF that is not signed yet: writing a
file anew breaks its signatures.

```text
the PDF is encrypted, and not with AES-256 and the passwords given
```

The password is wrong, or the PDF is encrypted with AES-128 or RC4, which pdfblaze cannot sign.
`qpdf --password=… --encrypt --user-password=… --owner-password=… --bits=256 -- in.pdf out.pdf`
encrypts it with AES-256 instead (for a PDF that is not signed yet).

```text
the permissions of the encrypted PDF do not allow adding a signature field: it needs its owner password
```

The user password opened the PDF, and its permissions forbid changing it or adding annotations,
which a new signature field needs. Give the owner password. The other refusals say why: a
missing password, a certification or a signature that allows no changes, a page tree whose counts
are wrong, a page the area of a visible signature names that the PDF lacks
([pdf.md](pdf.md#sign-a-finished-pdf)).

### A PDF cannot be merged

```text
Error: terms.pdf has 4 pages, not page 5
```

`pdfblaze merge` names the file that cannot be merged: it is encrypted, is no PDF or damaged
beyond repair, or lacks a page that `--pages` names. The worker and the Rust crate name the PDF
by its index among those given, from 0 (`the PDF at index 1 is encrypted; only PDFs without
encryption can be merged`). See [pdf.md](pdf.md#when-a-pdf-cannot-be-merged). With `--keep-tags`,
PDF/UA-1 files need a `--title` for the merged PDF, and a `--language` where they have different
ones (`the document does not meet PDF/UA-1: the merged PDF of PDF/UA-1 files that keeps their
tags needs a title`). Pages that are no page numbers (`--pages 0`) end the command with exit
code 1 as well ([cli.md](cli.md#exit-codes)).

### The PDF cannot be saved

```text
Error: writing /var/www/storage/invoices/2026-0042.pdf
```

The directory does not exist or is not writable. `pdfblaze render` does not create directories.

### An internal error

```text
internal error while rendering: …
```

pdfblaze stopped where it should not. This is a bug; please report it with the document.

## Read diagnostics

Every render reports the diagnostics of its document: what pdfblaze ignored or could not load,
with the position in the source. The command line prints them on standard error, the worker sends
them in the `diagnostics` of `P` and `E` ([protocol.md](protocol.md#rendering)), and the Rust crate
returns them in `Output::diagnostics` ([rust.md](rust.md#the-output)).

```text
$ pdfblaze render assets/invoice.html -o invoice.pdf
html:4: warning[resource.not-loaded]: stylesheet `css/missing.css` could not be loaded
<style> 1:1:34: warning[css.unknown-property]: unknown property `colr`; the declaration is ignored
resources: warning[resource.not-loaded]: image `https://example.com/a.png` could not be loaded
```

Each line reads `source:line:column: severity[code]: message`. The source is `<style> 1` for the
first `<style>` element, the URL of a linked or imported stylesheet, the name of a stylesheet
handed over with the document, `html` for the markup, `resources` for loaded files and `pdf` for the output.

| Code | Meaning |
|---|---|
| `css.unknown-property` | A property pdfblaze does not know; the declaration is ignored. |
| `css.invalid-value` | A value the property does not take; the declaration is ignored. |
| `css.parse-error` | A rule or declaration that cannot be parsed; it is ignored. |
| `css.unparsable` | Rules or declarations the CSS parser cannot handle are left out. |
| `css.too-deep` | Blocks or functions nest too deep; the stylesheet is ignored. |
| `html.too-deep` | Elements nest hundreds of levels deep; the rest of the document is left out (severity `error`). |
| `resource.not-loaded` | A stylesheet, image, font or SVG reference could not be loaded ([resources.md](resources.md)). |
| `image.unsupported` | An image is not PNG, JPEG, GIF, WebP, BMP, TIFF, AVIF, SVG or PDF, or not a valid SVG, or a PDF that needs a password or is PDF 2.0. |
| `image.too-large` | An image has more than 200 megapixels, or a PDF image more than 128 MiB of data or content. |
| `image.broken` | An image could not be decoded and is left out, or a PDF image names a page its file does not have. |
| `font.unsupported` | A file is not a font pdfblaze can read, or an installed font has no glyphs it can draw. |
| `font.missing-glyph` | No font has a glyph for some characters; they are drawn as empty boxes ([fonts.md](fonts.md)). |
| `font.unreadable` | A font of a `--font-dir` could not be read when a document first used it (removed, or kept out by a sandbox); its text is set in Inter. |
| `frame.limit` | The documents in frames reach their limit; later frames show nothing. |
| `layout.too-many-pages` | The document reaches the limit of 10,000 pages; what follows is left out. |
| `limit.memory` | The document needs more memory than its budget and is not rendered (severity `error`; [The document exceeded its limits](#the-document-exceeded-its-limits)). |
| `limit.time` | The document took longer than its time limit and is not rendered (severity `error`). |
| `pdf.layers-unsupported` | PDF/A-1 has no layers: what `-pdfblaze-layer` puts on one is printed as if it had none ([extensions.md](extensions.md#layers-that-show-on-screen-or-in-print)). |
| `pdf.layer-shown` | PDF/A and PDF/UA do not let layers depend on printing: a layer with `screen` or `print` shows in both. |
| `pdf.view-ignored` | Part of the initial view is left out: a page mode or page layout that PDF/A-1b (PDF 1.4) does not have, a page to open at that the document does not have, or a zoom that is not a positive number ([pdf.md](pdf.md#choose-how-the-pdf-opens)). |
| `pdf.conformance-raised` | Factur-X needs PDF/A-3; a PDF/A-2 level was raised to the PDF/A-3 level of the same letter, PDF/A-1b to PDF/A-3b. |
| `invoice.profile-mismatch` | The invoice XML declares another profile than the one given. |
| `invoice.profile-unknown` | The invoice XML declares no Factur-X profile. |

Declarations in `style` attributes are not reported. Diagnostics of documents in frames are not
reported either.

## It looks different from Chrome

pdfblaze aims to print like Chrome on Linux. When a PDF differs from Chrome's, check these first.

- **Fonts.** Chrome uses the fonts installed on the machine; pdfblaze does not by default, so that
  every machine prints the same. A family pdfblaze does not have falls back, in the end to the
  built-in Inter, and so does text without a `font-family`, which Chrome sets in a serif font
  ([Why is my text in Inter, or in the wrong font?](#why-is-my-text-in-inter-or-in-the-wrong-font)).
  Load the fonts with `@font-face`, put them in a font directory, or turn on
  `--system-fonts` ([fonts.md](fonts.md)). Look for `resource.not-loaded` diagnostics of fonts.
- **Paper size.** Without `@page { size }`, pdfblaze prints A4; Chrome uses the paper size of its
  print settings, which is Letter in the United States. Set the size in the document:
  `@page { size: A4 }` or `@page { size: letter }`.
- **Margins.** Chrome's print dialog has its own margin settings. Set `@page { margin: … }` in
  the document and choose "Default" margins in Chrome to compare.
- **Print media.** pdfblaze applies `@media print` rules and never `@media screen` ones, as Chrome
  does when it prints. A page that looks right in the browser window can differ in print: compare
  with Chrome's print preview, not with the window. Tailwind's `print:` variants apply.
- **Width of the page.** Media queries and viewport units see the page area, not a browser
  window: A4 with pdfblaze's default margins is about 720 px wide, below Tailwind's `md` breakpoint
  (768 px). In Chrome's print preview, the page area is below it too.
- **Backgrounds.** pdfblaze prints backgrounds and shadows. Turn on "Background graphics" in
  Chrome's print dialog to compare.
- **Headers and footers.** Chrome adds the date, title and URL in its own headers and footers;
  turn them off in the print dialog. pdfblaze prints only the margin boxes of `@page`.
- **Scripts.** pdfblaze runs no JavaScript. Content that scripts create in the browser (charts,
  client-side templates) is missing; render it on the server.
- **Remote resources.** Images, fonts and stylesheets with `https://` URLs are not loaded
  ([resources.md](resources.md)).
- **Form controls.** pdfblaze writes the texts of form controls (button labels, date formats) in
  the language of the control's `lang`, else the engine's `locale`; Chrome writes them in the
  language of its user interface.

[css.md](css.md) lists where pdfblaze deliberately differs from Chrome, and
[paged-media.md](paged-media.md) describes pages, margins and headers.

## FAQ

### How do I add page numbers, headers and footers?

With `@page` margin boxes in the document. A running element repeats an element of the
document in a margin box:

```css
@page {
  @top-left { content: element(letterhead); }
  @bottom-right { content: "Page " counter(page) " of " counter(pages); }
}
.letterhead { position: running(letterhead); }
```

See [paged-media.md](paged-media.md).

### Why is my text in Inter, or in the wrong font?

pdfblaze uses only the fonts you give it. A family it does not have falls back to the built-in Inter,
and so do `serif` and text without any `font-family`: pdfblaze has no serif font. With fonts in a font
directory, the fallback is the first font found there instead (in alphabetical order of the
files' paths), which may not be the one you expect. Name the family in your CSS
(`body { font-family: "Source Serif 4" }`), or set the generic families on the engine
([fonts.md](fonts.md#set-the-generic-families)):

```sh
pdfblaze render invoice.html -o invoice.pdf --font-dir fonts --serif "Source Serif 4" --sans-serif Inter
```

### How do I force a page break?

```css
.page-break { break-before: page; }
```

### Why is the PDF so large?

Mostly because of photos. A PDF keeps the pixels of PNG, WebP and AVIF images without loss,
which takes many times the room of a WebP or AVIF photo. `--image-quality 80` (`imageQuality` in a
worker request) writes opaque images as JPEGs instead; images with
transparent pixels stay as they are, so save photos without an alpha channel
([pdf.md](pdf.md#make-photos-smaller)). JPEG files are embedded as they are either way. Pdfblaze
does not scale images down: a photo straight from a camera has far more pixels than a page
shows, so scale it first. Without images, `--untagged` saves the tags of large tables
([pdf.md](pdf.md#file-size-and-compression)).

### Can I fetch images from a URL?

Not through pdfblaze. Hand them over with the document, or answer the worker's questions for
them with what you fetch from the hosts you allow ([resources.md](resources.md)); for many
images, fetch them before the render or answer
[many at once](protocol.md#many-resources-at-once).

### Can pdfblaze render a page of my running site?

No. pdfblaze renders HTML that you give it. Render the page's HTML on the server, and make its
files available through the base directory or `--root`.

### Migrating from Dompdf

Dompdf supports CSS 2.1 with some additions, without flex or grid. With pdfblaze, layouts with flex,
grid, `calc()` and custom properties work as in Chrome, so the table-based workarounds can go.
Where Dompdf renders inside your program, pdfblaze runs as the `pdfblaze` command or a worker
process ([cli.md](cli.md)); the templates move like this:

| Dompdf | pdfblaze |
|---|---|
| `$dompdf->setPaper('A4', 'landscape')` | `@page { size: A4 landscape }` |
| `chroot` | the input's directory, or `--root` |
| `isRemoteEnabled` | not available; hand the resources over with the document |
| `<script type="text/php">` for page numbers | `counter(page)` and `counter(pages)` in `@page` margin boxes |
| `isPhpEnabled`, `isJavascriptEnabled` | not available |

Fonts that Dompdf loaded from `@font-face` load the same way; fonts registered in its font
cache go into a font directory.

### Migrating from mPDF

mPDF has its own HTML and CSS support, with page features written as custom tags and
placeholders. pdfblaze uses standard CSS for them.

| mPDF | pdfblaze |
|---|---|
| `new Mpdf(['format' => 'A4', 'margin_left' => 20, …])` | `@page { size: A4; margin: 20mm }` |
| `SetHTMLHeader()`, `SetHTMLFooter()`, `<htmlpageheader>` | `@page` margin boxes with running elements |
| `{PAGENO}`, `{nbpg}` | `counter(page)`, `counter(pages)` |
| `<pagebreak>` | `break-before: page` |
| `PDFA`, `PDFAauto` | `--pdfa 3b` |
| `SetAssociatedFiles()` | `--attach` or `--factur-x` |
| `fontDir`, `fontdata` | `@font-face`, or `--font-dir` |
| `SetTitle()`, `SetAuthor()`, `SetCreator()` | `<title>`, `<meta name="author">`, `<meta name="generator">` |
| `SetWatermarkText()` | a positioned element or a background in the document |
| `SetDocTemplate('letterhead.pdf')` | `@page { background: url(letterhead.pdf) no-repeat }`, positioned by minus the margins ([page templates](paged-media.md#use-a-pdf-as-page-template)) |
| `SetDocTemplate('letterhead.pdf', true)` (the template's pages in turn) | `@page :nth(2n) { background-image: url(letterhead.pdf#page=2) }`, and so on for more pages |
| `SetPageTemplate()`, `UseTemplate()` of one page | `@page :first { background-image: url(letterhead.pdf#page=1) }`, or a named page |

### Migrating from Browsershot, Snappy or other browser-based tools

Browsershot runs Chrome through Puppeteer and Node;
Snappy runs wkhtmltopdf, an old WebKit. pdfblaze needs neither. HTML and CSS that print well in
Chrome print the same in pdfblaze; what changes is everything around them:

| Browsershot / Snappy | pdfblaze |
|---|---|
| `Browsershot::html($html)->format('A4')->margins(…)->save('x.pdf')` | `@page { size: A4; margin: … }` and `pdfblaze render x.html -o x.pdf` |
| `->showBackground()` | not needed: backgrounds always print |
| `->headerHtml()`, `->footerHtml()`, `--header-html` with `pageNumber` and `totalPages` | `@page` margin boxes with `counter(page)` and `counter(pages)` |
| `->emulateMedia('screen')` | not available: pdfblaze applies print styles; move rules out of `@media screen` |
| `->waitUntilNetworkIdle()`, `->setDelay()`, JavaScript | not available: no network, no scripts |
| `Browsershot::url('https://…')`, `$snappy->generate($url, …)` | render the HTML yourself and pipe it into `pdfblaze render - -o -` |
| Assets loaded from the running site | files inside the input's directory or `--root`, or resources handed over with the document |

For Snappy and wkhtmltopdf, [Coming from wkhtmltopdf](from-wkhtmltopdf.md) maps its flags to CSS and to the options of the command line.

Remove Chrome, Node, Puppeteer or wkhtmltopdf from the servers once nothing else needs them.
