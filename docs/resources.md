# Resources

A document refers to other files: images, stylesheets, fonts, SVG sprites, the documents of
frames. pdfblaze loads them only from places you allow. It never goes to the network, never reads a
file outside the directory you name, and runs no scripts. This page describes where resources
come from, and so the security model.

## Where a resource comes from

For every URL in a document, pdfblaze tries these sources in this order and takes the first that has
the resource:

1. **A `data:` URL**: the data in the URL itself, base64 or percent-encoded.
2. **The resources handed over** with the document: `resource(url, data)` in Rust, `resources` in
   a request of the [worker protocol](protocol.md#rendering).
3. **The loader**: in Rust a `ResourceLoader`, over the worker protocol the caller, which the
   worker asks with `?` and `Q`.
4. **A file inside the root directory**, if a base directory is set.

The command line has the first and the last: `pdfblaze render` reads files from the input's
directory or `--root`.

If none has it, the resource is missing: the document renders without it and the PDF's
diagnostics say so (`resource.not-loaded`).

```rust
let document = Document::html(html)
    .base_directory("resources/pdf")
    .resource("logo.png", tenant_logo)
    .loader(Arc::new(media));
```

## Read files from a base directory

Without a base directory, pdfblaze reads no files at all. With one, relative URLs resolve against
it, and only files inside it are read. On the command line it is the directory of the input file
(the current directory for `-`), in Rust `base_directory()`, in the worker protocol `base`:

```sh
pdfblaze render resources/pdf/invoice.html -o invoice.pdf
# <link rel="stylesheet" href="css/invoice.css"> and <img src="images/logo.png">
# read resources/pdf/css/invoice.css and resources/pdf/images/logo.png
```

A query or fragment (`logo.png?v=2`, `icons.svg#check`) is not part of the file name. Percent
escapes are decoded (`my%20logo.png` is `my logo.png`). Data handed over and the loader are looked
up by the URL as written first and, for a URL with a fragment (`icons.svg#check`), by the URL
without it next; the file is loaded once for all its fragments.

## Allow a larger directory with a root

The root is the directory that files may come from. It is the base directory unless you set it
(`--root`, `root()` in Rust, `root` in the worker protocol), and it must contain the base
directory. Use it when the document's URLs lead out of its own directory:

```sh
pdfblaze render resources/pdf/invoices/invoice.html -o invoice.pdf --root resources/pdf
```

```html
<!-- resources/pdf/invoices/invoice.html -->
<link rel="stylesheet" href="../shared/base.css">  <!-- resources/pdf/shared/base.css -->
```

Anything that leads outside the root is refused: `..` past the root, absolute file paths
(`/etc/passwd` is looked up as `<root>/etc/passwd`), and symbolic links that point outside it.

## URLs that start with `/`

A URL that starts with `/` resolves against the root, as on a web server:

```sh
# <img src="/images/logo.png" alt="ACME"> reads public/images/logo.png
pdfblaze render public/invoices/invoice.html -o invoice.pdf --root public
```

Without a root of its own, it resolves against the base directory.

## Hand over data

Data handed over gives pdfblaze the data for a URL, so it does not have to be a file: a logo from
the database, a chart drawn by the application, a stylesheet built at runtime. In Rust it is
`resource(url, data)`, in the worker protocol an entry of `resources` with its data block:

```rust
let document = Document::html(r#"<img src="logo.png" alt="ACME"><img src="chart.svg" alt="Revenue by month">"#)
    .resource("logo.png", company_logo_png)
    .resource("chart.svg", chart_svg.into_bytes());
```

The URL must match the URL that pdfblaze asks for:

- In the document, that is the URL as written in the attribute: `<img src="logo.png">` asks for
  `logo.png`, `<img src="./logo.png">` for `./logo.png`.
- In a stylesheet that was loaded from a URL (`<link href="css/main.css">`, `@import`), relative
  URLs are resolved against the stylesheet first, as in browsers: `url(img/bg.png)` in
  `css/main.css` asks for `css/img/bg.png`, and `@import "more.css"` there for `css/more.css`.
- In a frame's document (`<iframe src="frames/page.html">`), relative URLs are resolved against
  the frame's URL: `style.css` in `frames/page.html` asks for `frames/style.css`.

Resources handed over work without a base directory. They are also the only way, besides
`data:` URLs and the loader, to provide resources for a document that has no files.

## Answer requests with a loader

A loader gets each URL that was not handed over, as described above, and returns its data or
nothing. In Rust it is a `ResourceLoader` given with `loader()`, whose `load` returns `Some(data)`
or `None` ([rust.md](rust.md#load-resources)). Over the worker protocol, a request with `ask`
makes the worker ask the caller with `?`, and the caller answers with `r`, with the data or
`found: false` ([protocol.md](protocol.md#rendering)). The command line has no loader.

```rust
use std::collections::HashMap;

use pdfblaze::ResourceLoader;

/// Answers `media://` URLs with the application's media, by key.
struct Media(HashMap<String, Vec<u8>>);

impl ResourceLoader for Media {
    fn load(&self, url: &str) -> Option<Vec<u8>> {
        let key = url.strip_prefix("media://")?;   // None: pdfblaze looks for a file
        self.0.get(key).cloned()
    }
}
```

pdfblaze asks the loader before it looks for a file; when the loader has nothing, it tries the
file in the root. The loader sees every URL the document refers to that is not a `data:` URL or
handed over, including `https://…` URLs. It decides what to hand out. pdfblaze does not go to the
network, but your loader may, under your own rules: check the host against a list, set a timeout,
and keep in mind that a document from user input can name any URL. The
[recipe below](#remote-images-through-the-loader-with-a-host-allowlist) shows how.

The loader is asked once for each URL in a render, whatever it answers, however often the
document names the URL.

The render waits while the loader runs, and that time counts against the document's
[time limit](cli.md#limits).

## Remote images through the loader, with a host allowlist

pdfblaze fetches nothing, so `<img src="https://cdn.example.com/products/4711.jpg">` is missing from
the PDF until a loader answers it. A loader that fetches whatever URL it gets is a hole in
your server (server-side request forgery): a document built from user input can name
`http://169.254.169.254/…`, `http://localhost:9200/…` or a host of your internal network, and
the answer ends up in a PDF the user reads. Fetch only what passes all of these:

- **`https` only.** No `http`, `file`, `ftp`, `gopher` or anything else.
- **A host from your list, compared exactly.** Parse the URL with a URL parser, lower the host,
  and compare it with each entry of the list for equality. No substring, suffix or regular
  expression match: `cdn.example.com.evil.test` and `evil.test/cdn.example.com` pass those.
  Refuse URLs with a user name or a port.
- **No redirects.** An allowed host that redirects to `http://10.0.0.5/` leads the request where
  the list does not. Turn redirects off and take only a `200`.
- **A timeout.** The render waits for the loader.
- **A size limit**, enforced while the data arrives.

The list holds the names of hosts you trust to serve images: your CDN, your storage bucket. An IP
address, `localhost` or an internal host never belongs on it, and neither does a host where users
upload what they like under any path, unless you check the path too.

In Rust, with the [`url`](https://crates.io/crates/url) crate for the check, and `fetch` standing
for the HTTP client of your choice:

```rust
use pdfblaze::ResourceLoader;
use url::Url;

/// Resources from the https URLs of a list of hosts.
struct AllowedHosts {
    hosts: Vec<String>,
}

impl AllowedHosts {
    fn allows(&self, url: &str) -> bool {
        // Url::parse lowers the host of an https URL.
        let Ok(url) = Url::parse(url) else { return false };
        url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none()
            && url.host_str().is_some_and(|host| self.hosts.iter().any(|allowed| allowed == host))
    }
}

impl ResourceLoader for AllowedHosts {
    fn load(&self, url: &str) -> Option<Vec<u8>> {
        if !self.allows(url) {
            return None;
        }
        // No redirects, a timeout and a size limit; Some only for a 200.
        fetch(url)
    }
}
```

A caller of the worker makes the same checks before it answers a `?` with data.

Everything the loader refuses or fails to fetch is not found: the image is left out, and the
diagnostics name it as `resource.not-loaded`. An image that must not be missing is better caught
with `--strict` in a test than by a loader that fails the render.

A loader's `load` fetches one URL after the other, and the render waits for each. For a document
with many remote images, fetch them before the render, as the next section shows, or answer many
URLs [at once](#answer-many-requests-at-once).

## Fetch remote images before the render

Where the application knows the URLs before it renders, such as the product images of a catalog,
it can fetch them all at once and hand them over. pdfblaze then asks for nothing, and fifty images
take as long as the slowest one, not as long as all of them together.

```rust
// `fetched`: the images, by their URLs as the document writes them, each once, only those of the
// allowed hosts, fetched concurrently; those that failed are left out.
let mut document = Document::html(html);
for (url, data) in fetched {
    document = document.resource(url, data);
}
```

The same rules apply as for a loader: the list of hosts, no redirects, a timeout. The URL must be
exactly the one the document writes (see [above](#hand-over-data)). An image that was not fetched
is missing from the PDF with a `resource.not-loaded` diagnostic, unless a loader or a file
answers it.

## Answer many requests at once

Where the URLs are not known before the render, as with a stylesheet that names its images or a
document someone else wrote, the loader can do the same from inside it. pdfblaze knows most of a
document's resources before it uses them and asks for them together: the linked stylesheets,
then the first font file of each `@font-face` rule, then the images, at most 64 URLs at a time.
In Rust, `ResourceLoader::load_many` gets them ([rust.md](rust.md#load-many-resources-at-once));
over the worker protocol, a request with `ask` and `askMany` makes the worker ask with `Q`, which
the caller answers with `q` ([protocol.md](protocol.md#many-resources-at-once)). The loader
fetches them concurrently and answers with what it found.

A URL the loader leaves out is not found: pdfblaze looks for a file inside the root next, so
relative URLs and files keep working beside the remote images. The rules of the
[allowlist](#remote-images-through-the-loader-with-a-host-allowlist) apply here as there.

What to know about the calls:

- Each URL comes once in a render, in the order `load` (or `?`) would get them. The PDF does not
  depend on which of the two answers.
- Resources that only show while others are read come one at a time, to `load` (or as `?`): the
  stylesheets of `@import` rules, a later source of a font whose first could not be loaded, the
  sprites and images of inline SVG, and the documents of `<iframe>`s.
- Over the worker protocol, the answers to one `Q` travel to the worker in one frame of at most
  1 GiB. Sixty-four product photos are no concern; scans of 20 MB each are better left as files
  in the base directory.
- pdfblaze still fetches nothing itself: no HTTP client comes with it, and the rules stay yours
  ([ADR 9](adr/0009-resources-in-batches.md)).

## Keep what a loader fetched

pdfblaze asks the loader again for every document. A loader that keeps what it fetched, in memory
or on disk, answers the next document that names the URL without the network:

- Keep only what was found. A URL the loader did not have is asked for again with the next
  document, so that an image that was missing for a moment does not stay missing.
- Keep documents of different tenants apart if the same URL means different data for them.
- Data handed over and files are never asked for; they do not reach the loader.

A cache that holds images makes a PDF depend on what was fetched earlier. For PDFs that must be
the same every time, such as invoices, keep the files in the base directory instead.

## `data:` URLs

`data:` URLs work everywhere a URL does, base64 or percent-encoded:

```html
<img src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAA…" alt="">
<link rel="stylesheet" href="data:text/css,p%20%7B%20color%3A%20navy%20%7D">
```

A document of a frame that comes from a `data:` URL loads nothing else.

## Images

`<img>`, `<picture>` and `srcset`, CSS backgrounds, `mask`, `list-style-image`, `border-image`,
`content: url()`, and SVG clip paths, masks, filters and `<use href="sprite.svg#id">` in other
files load as resources.

| Format | Notes |
|---|---|
| PNG | Also with `gAMA`, converted to sRGB as Chrome converts them. |
| JPEG | CMYK JPEGs without a profile are converted to sRGB as in Chrome. |
| GIF | |
| WebP | |
| AVIF | 8, 10 and 12 bits, 4:2:0, 4:2:2, 4:4:4 and monochrome, with alpha, grids and the first frame of an animation, as in Chrome. |
| BMP | 1 to 32 bits per pixel, RLE, bottom-up and top-down, with alpha where a mask says so, as in Chrome. |
| TIFF | Not shown by Chrome, but by Safari: scans and receipts, uncompressed, LZW, Deflate, PackBits, CCITT Group 4 (fax) and JPEG; gray, RGB and CMYK, 1 to 16 bits. The first image of a file with several pages. |
| PDF | Not shown by Chrome, but by Safari and Prince: a page of the file (`#page=2` names one, the first without), drawn as vector graphics with its text and fonts, as large as its crop box. See [page templates](paged-media.md#use-a-pdf-as-page-template). |
| SVG | Drawn as vector graphics. An SVG image does not see the document's `@font-face` fonts; its own `@font-face` rules load fonts only from `data:` URLs, as in Chrome. |

JPEG, PNG, WebP and TIFF images stand as their EXIF or TIFF orientation says, AVIF images as their
`irot` and `imir` say. `<picture>` sources and `srcset` are chosen as Chrome chooses them; JPEG XL
sources are skipped, as pdfblaze cannot decode them, and TIFF sources are taken, as in Safari.

An image that cannot be used is left out, and a diagnostic says why:

| Code | Message |
|---|---|
| `resource.not-loaded` | image `…` could not be loaded |
| `image.unsupported` | image `…` is not a PNG, JPEG, GIF, WebP, BMP, TIFF, AVIF, SVG or PDF image |
| `image.unsupported` | image `…` is not a valid SVG image |
| `image.too-large` | image `…` has more than 200 megapixels |
| `image.broken` | image `…` could not be decoded and is left out |
| `image.broken` | image `…` is a PDF file that could not be read |
| `image.broken` | image `…` names page 3 of a PDF file of 2 pages |
| `image.unsupported` | image `…` is a PDF file that needs a password, which pdfblaze does not open |
| `image.unsupported` | image `…` is a PDF 2.0 file, newer than the PDF 1.7 pdfblaze writes |
| `image.too-large` | image `…` is a PDF file larger than 128 MiB, or its page holds more than 128 MiB of content |

## Stylesheets

Stylesheets come from `<style>` elements, `<link rel="stylesheet" href="…">`, `@import` and
the stylesheets added with the document (`stylesheet()` in Rust, `stylesheets` in the worker
protocol):

```html
<link rel="stylesheet" href="css/invoice.css">
<style>
  @import url("css/print.css") print;
  @import "css/theme.css" layer(theme);
</style>
```

- A linked stylesheet loads as a resource. One that cannot be loaded is reported:
  `html:4: warning[resource.not-loaded]: stylesheet `css/missing.css` could not be loaded`.
- `@import` loads its stylesheet as a resource, with the media queries, `supports()` condition
  and `layer()` of its rule, up to eight levels deep. One that cannot be loaded is reported as
  "stylesheet `…` could not be imported".
- Relative URLs in a linked or imported stylesheet resolve against the stylesheet's URL.
- A stylesheet added with the document applies after the document's stylesheets. Its relative
  URLs resolve against the base directory.

## Fonts

`@font-face` rules load their fonts as resources: TTF, OTF, WOFF and WOFF2, with variable fonts
and `unicode-range`.

```css
@font-face {
  font-family: "Corporate Sans";
  src: url("fonts/CorporateSans.woff2") format("woff2");
  font-weight: 100 900;
}
```

pdfblaze loads the first source that Chrome would load and passes over formats and technologies
Chrome does not load. A font that cannot be loaded is reported ("font `…` could not be loaded"),
one that is not a font pdfblaze can read too ("`…` is not a font pdfblaze can read",
`font.unsupported`). Fonts from directories, generic families and system fonts are described in
[fonts.md](fonts.md).

## Load web fonts through the loader

A stylesheet of Google Fonts, Bunny Fonts or a similar service is a resource like any other:

```html
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Roboto:wght@400;700&display=swap">
<style>
  body { font-family: Roboto, sans-serif; }
</style>
```

pdfblaze does not fetch it, so without a loader the text falls back to the next family and the
diagnostics report the stylesheet as `resource.not-loaded`. A loader can fetch it:

1. pdfblaze asks the loader for the stylesheet's URL, as written in the `<link>` or in an
   `@import url(…)`.
2. The stylesheet's `@font-face` rules name the font files, on Google Fonts with URLs of
   `https://fonts.gstatic.com/…`. pdfblaze asks the loader for the file of each rule, whether the
   text uses it or not. Relative URLs in the stylesheet resolve against the stylesheet's URL
   first, as in browsers.

The loader answers both kinds of URL, for the hosts you allow, with a timeout, and keeps what it
fetched: pdfblaze asks again for every document ([above](#keep-what-a-loader-fetched)). The
[`AllowedHosts` loader](#remote-images-through-the-loader-with-a-host-allowlist) with
`fonts.googleapis.com` and `fonts.gstatic.com` (or `fonts.bunny.net`) on its list fetches them.

Google Fonts chooses the format of the files by the `User-Agent` of the request: WOFF2 in pieces by
`unicode-range` for a browser, other formats such as TrueType for a client it does not know, such
as one without a `User-Agent`. pdfblaze reads either.

Fonts from a service can change from one request to the next, and every render that misses the
cache waits for the network. For PDFs that must look the same every time, such as invoices,
download the font files once and load them with `@font-face` from the base directory, or put them
into a font directory ([fonts.md](fonts.md#load-fonts-with-font-face)). Then no network is needed
when the PDF is rendered.

## Frames: `<iframe>`, `<object>` and `<embed>`

An `<iframe>` (its `srcdoc`, else its `src`), and an `<object>` or `<embed>` whose resource is an
HTML document, shows that document as Chrome prints it: laid out at the frame's size, not
paginated, cut off at the frame's edges.

```html
<iframe src="frames/terms.html" style="width: 100%; height: 120mm; border: 0"></iframe>
<iframe srcdoc="<p>Inline document</p>"></iframe>
```

A frame's document loads like any other resource: a `data:` URL, the resources handed over, the
loader, or a file inside the root. Its own relative URLs resolve against its URL. Scripts in it
do not run. Frames nest at most 8 deep, and one render lays out at most 256 documents in frames
with 8 MiB of markup together; past that limit, frames show nothing and a `frame.limit` warning
says so. The diagnostics of documents in frames are not reported.

Text files and images in frames show as Chrome shows them.

## What is never loaded

- **The network.** URLs with `http:`, `https:`, `ftp:` or a host (`//cdn.example.com/…`) are
  never fetched by pdfblaze. Only a loader of yours can answer them.
- **Files outside the root**, through `..`, absolute paths or symbolic links. A URL with a scheme
  (`file:///etc/passwd`) is never read as a file.
- **Files at all**, when no base directory is set.
- **Scripts.** `<script>` does not run, and neither do event handlers or `javascript:` URLs.
  Content that a script would create in a browser, such as a chart drawn by JavaScript, is
  missing. Render it on the server as SVG or an image and hand it over.

Links (`<a href="https://…">`) are different: they become links in the PDF and load nothing.

## Diagnostics for missing resources

Every resource that is missing shows in the diagnostics: on standard error for `pdfblaze render`,
in `Output::diagnostics` in Rust, in the `diagnostics` of `P` over the worker protocol:

```sh
pdfblaze render assets/invoice.html -o invoice.pdf
```

```text
html:4: warning[resource.not-loaded]: stylesheet `css/missing.css` could not be loaded
resources: warning[resource.not-loaded]: image `https://example.com/a.png` could not be loaded
resources: warning[resource.not-loaded]: image `../outside/x.png` could not be loaded
```

With `--strict`, any diagnostic makes `pdfblaze render` fail instead, without a PDF, which helps
to catch missing files in tests. Long `data:` URLs are cut short in the messages.
