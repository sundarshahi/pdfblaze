# pdfblaze documentation

pdfblaze turns HTML and CSS into PDF the way Chrome prints them, without a browser: one binary
for the command line and any language, and a Rust crate.

## Start here

| I want to… | Read |
|---|---|
| Print my first PDF on my own machine, in five minutes | [Getting started](getting-started.md) |
| Print PDFs from my web application on a server | [Use it on a server](server.md) |
| Move templates from wkhtmltopdf, Snappy, Dompdf or Chrome | [Coming from wkhtmltopdf](from-wkhtmltopdf.md), [Troubleshooting](troubleshooting.md#it-looks-different-from-chrome) |
| Know whether a CSS feature works | [CSS reference](css.md) |
| Put headers, footers and "page 2 of 5" on every page | [Paged media](paged-media.md) |
| Make e-invoices, PDF/A, accessible or signed PDFs | [The PDF](pdf.md) |

## Guides

- [Getting started](getting-started.md): install the binary, print the first PDF on the command
  line and from another language.
- [Use it on a server](server.md): install on Linux or in Docker, call it from Rails, Django,
  Node or Go, a pool of workers, limits, security and a checklist before going live.
- [Resources](resources.md): where images, style sheets, fonts and frames come from, and what
  pdfblaze never loads.
- [Deployment](deployment.md): every platform, Alpine, servers without access to GitHub,
  binaries of your own, worker memory, speed and reproducible PDFs.
- [Troubleshooting](troubleshooting.md): error messages, diagnostics, differences from Chrome, and
  moving from Dompdf, mPDF, Browsershot or Snappy.
- [Coming from wkhtmltopdf](from-wkhtmltopdf.md): the flags of wkhtmltopdf and Snappy as CSS,
  headers and footers, page numbers and tables of contents.
- [Stability and upgrades](stability.md): what the public API is, what a release may change,
  deprecations and the supported versions of Rust and the platforms.
- [Docs for AI assistants](ai-assistants.md): `llms.txt` and an MCP server for coding assistants.

## Writing documents

- [CSS reference](css.md): what pdfblaze supports, what it does differently from Chrome and what it
  does not support.
- [Paged media](paged-media.md): page sizes and margins, headers and footers, page numbers, page
  breaks, tables across pages, tables of contents, print shop marks.
- [Fonts](fonts.md): the built-in font, font directories, `@font-face`, system fonts, fallback,
  OpenType features and languages.
- [Extensions](extensions.md): what pdfblaze adds where CSS has no way, such as carry-over rows in
  tables that break across pages.
- [Compatibility](compatibility.md): how much of CSS pdfblaze gets right, measured.

## The PDF

- [The PDF](pdf.md): metadata, links and the outline, tagged and accessible PDF (PDF/UA), PDF/A,
  attachments, electronic invoices (ZUGFeRD, Factur-X, XRechnung), passwords, signatures,
  reproducible output, merging finished PDFs into one.

## Using it from code

- [Command line](cli.md): every option of the `pdfblaze` binary.
- [Worker protocol](protocol.md): how a program in any language talks to the binary; ready
  clients for [Ruby](../examples/worker.rb) and [Python](../examples/worker.py).
- [Rust library](rust.md): the engine as a Rust crate.
- [C library (experimental)](ffi.md): the engine in-process, for C and other languages.

## The project

- [Releasing](releasing.md): how a release reaches GitHub.
- [Architecture decision records](adr/): why pdfblaze is built the way it is.
