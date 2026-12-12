# Getting started

pdfblaze turns HTML and CSS into PDF the way Chrome prints them. It is one binary, `pdfblaze`,
which runs on its own: there is no browser, Node, Python or Docker image to install. Use it on the
command line, from any language through standard input and output, or as a
[Rust crate](rust.md).

## Requirements

One of these platforms:

| System | Architectures | Binary |
|---|---|---|
| Linux with glibc (2.17 or newer) | x64, arm64 | `pdfblaze-x86_64-unknown-linux-gnu`, `pdfblaze-aarch64-unknown-linux-gnu` |
| Linux with musl (Alpine) | x64, arm64 | `pdfblaze-x86_64-unknown-linux-musl`, `pdfblaze-aarch64-unknown-linux-musl` |
| macOS | x64 (Intel), arm64 (Apple silicon) | `pdfblaze-x86_64-apple-darwin`, `pdfblaze-aarch64-apple-darwin` |
| Windows | x64 | `pdfblaze-x86_64-pc-windows-msvc.exe` |
| FreeBSD (14 or newer, tested on 14 and 15) | x64 | `pdfblaze-x86_64-unknown-freebsd` |

Every platform prints the same PDF from the same input.

## Install the binary

Each [GitHub release](https://github.com/sundarshahi/pdfblaze/releases) has the binary for every
platform, with the SHA-256 of each in `SHA256SUMS`. Download the one for your platform, check it
and put it on the `PATH`:

```sh
gh release download v1.4.5 -R sundarshahi/pdfblaze -p pdfblaze-x86_64-unknown-linux-gnu -p SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
install -m 755 pdfblaze-x86_64-unknown-linux-gnu /usr/local/bin/pdfblaze
pdfblaze --version
```

The binary needs no system libraries and no installed fonts. [server.md](server.md) covers
servers and Docker images; [deployment.md](deployment.md) covers Alpine, servers without access to
GitHub and verifying a binary. A checkout of the repository builds it with `cargo build --release -p pdfblaze-cli` as `target/release/pdfblaze`.

## Your first PDF

Save this as `invoice.html`:

```html
<!doctype html>
<html lang="en">
<head>
  <title>Invoice 2026-0042</title>
  <style>
    @page {
      size: A4;
      margin: 20mm 18mm;
      @bottom-right { content: "Page " counter(page) " of " counter(pages); font-size: 9pt; }
    }
    body { font-family: sans-serif; }
    table { width: 100%; border-collapse: collapse; }
    th, td { border-bottom: 1px solid #ddd; padding: 4px; text-align: left; }
  </style>
</head>
<body>
  <h1>Invoice 2026-0042</h1>
  <table>
    <thead><tr><th>Item</th><th>Amount</th></tr></thead>
    <tbody><tr><td>Consulting</td><td>1,200.00 EUR</td></tr></tbody>
  </table>
</body>
</html>
```

and render it:

```sh
pdfblaze render invoice.html -o invoice.pdf
```

CSS that was ignored and resources that are missing are reported on standard error, one line
each; `--strict` fails on them instead ([cli.md](cli.md#read-and-write)).

The document describes itself, as in a browser: the page size and margins come from `@page`, the
PDF's title from `<title>` and its language from `<html lang>`. Without an `@page` rule, pages are
A4 (Chrome uses the paper size of its printer settings, often Letter).

Text is set in Inter, the font built into pdfblaze, until you add fonts of your own. pdfblaze has no
serif font: text without a `font-family`, which a browser sets in Times, comes out in Inter too,
and in the first font of your font directories once there are any. Put font files into a font
directory (`--font-dir fonts`) and name the family in your CSS, or say which families `serif`, `sans-serif` and
`monospace` stand for ([fonts.md](fonts.md#set-the-generic-families)).

### Images, stylesheets and fonts from files

Relative URLs resolve against the directory of the input file, and only files inside it are
read. `--root` names a larger directory that contains it, against which URLs starting with `/`
resolve:

```sh
pdfblaze render resources/pdf/invoice.html -o invoice.pdf --root resources   # <link href="../css/print.css">
```

URLs with `http:` or `https:` are never fetched. [resources.md](resources.md) describes where
resources come from and how to hand them over.

## From another language

`-` as the input reads the HTML from standard input, and `-o -` writes the PDF to standard output,
so any language that can start a process renders without temporary files. Relative URLs then
resolve against the current directory of the process. In Python:

```python
import subprocess

pdf = subprocess.run(
    ["pdfblaze", "render", "-", "-o", "-"],
    input=html.encode(), capture_output=True, check=True,
    cwd="resources/pdf",   # <img src="logo.png">, <link href="invoice.css">
).stdout
```

Exit code 1 means the document could not be rendered, with the reason on standard error after
`Error:` ([cli.md](cli.md#exit-codes)). Each `pdfblaze render` is a new process that loads its
fonts first. To render many documents, keep one `pdfblaze worker` running and send it documents
over its pipes ([protocol.md](protocol.md)); the engine is also a [Rust crate](rust.md).

## Where to go next

- [server.md](server.md): print PDFs from your web application on a server.
- [cli.md](cli.md): every option of the command line.
- [protocol.md](protocol.md): the worker protocol, for many documents from one process.
- [rust.md](rust.md): the engine as a Rust crate.
- [resources.md](resources.md): images, stylesheets, fonts and frames, and what pdfblaze never reads.
- [paged-media.md](paged-media.md): page sizes, margins, headers, footers and page numbers.
- [css.md](css.md): the CSS that pdfblaze renders.
- [fonts.md](fonts.md): web fonts, font directories and system fonts.
- [pdf.md](pdf.md): PDF/A, PDF/UA, attachments and ZUGFeRD/Factur-X invoices.
- [deployment.md](deployment.md): Docker, Alpine, servers without GitHub access and worker processes.
- [troubleshooting.md](troubleshooting.md): error messages, diagnostics and differences from Chrome.
