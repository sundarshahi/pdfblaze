# Use it on a server

This guide takes pdfblaze from a download to PDFs served by a web application: install the
binary, call it from your code, run several documents at once, and check the setup before going
live. It works the same for Rails, Django, Node, Go or anything else that can start a program.

pdfblaze is not a service that listens on a port. It is a program that your application starts:
HTML goes in through its standard input, the PDF comes out through its standard output. There is
no browser to keep alive, no port to secure and no extra container to run.

> [!TIP]
> In a hurry? [Install the binary](#1-install-the-binary), copy the
> [worker client](#3-a-pool-of-workers-for-web-applications) for your language, and run through
> the [checklist](#checklist-before-going-live).

## Choose how to call it

| | How | Pick it for | One-page invoice |
|---|---|---|---|
| **A** | [`pdfblaze render`, one process per document](#2-one-process-per-document) | scripts, cron jobs, a few PDFs a minute | about 20 ms, start included |
| **B** | [A pool of `pdfblaze worker` processes](#3-a-pool-of-workers-for-web-applications) | web applications, many PDFs | about 1.5 ms once running |
| **C** | [Either of them inside a background job](#4-large-documents-in-background-jobs) | reports of hundreds of pages, batches, emailing | the user does not wait |

Start with **A**: it is three lines of code. Move to **B** when PDFs are a busy part of the
application, and send large documents to **C** whatever you use.

## 1. Install the binary

Every [release](https://github.com/sundarshahi/pdfblaze/releases) has one binary for each
platform. On a Linux server, pick the one for its processor and check it against `SHA256SUMS`:

```sh
VERSION=1.4.4
case "$(uname -m)" in
  x86_64)        ARCH=x86_64 ;;
  aarch64|arm64) ARCH=aarch64 ;;   # AWS Graviton, Ampere
  *) echo "no pdfblaze binary for $(uname -m)" >&2; exit 1 ;;
esac
BASE=https://github.com/sundarshahi/pdfblaze/releases/download/v$VERSION
curl -fsSL -O "$BASE/pdfblaze-$ARCH-unknown-linux-gnu" -O "$BASE/SHA256SUMS"
sha256sum --check --ignore-missing SHA256SUMS
sudo install -m 755 "pdfblaze-$ARCH-unknown-linux-gnu" /usr/local/bin/pdfblaze
pdfblaze --version
```

That is all it needs: no system libraries, no fonts, no browser. The `-gnu` binaries run on every
maintained glibc distribution (Ubuntu, Debian, Amazon Linux, RHEL and its relatives); on Alpine,
use `-unknown-linux-musl` instead. [Deployment](deployment.md) lists every platform, servers
without access to GitHub and how to check a binary's build attestation.

### In a Docker image

Fetch the binary in a stage of its own and copy it into the image of your application. This
works for `linux/amd64` and `linux/arm64` builds alike:

```dockerfile
FROM debian:bookworm-slim AS pdfblaze
ARG TARGETARCH
ARG PDFBLAZE_VERSION=1.4.4
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
 && case "$TARGETARCH" in amd64) ARCH=x86_64 ;; arm64) ARCH=aarch64 ;; *) exit 1 ;; esac \
 && BASE=https://github.com/sundarshahi/pdfblaze/releases/download/v$PDFBLAZE_VERSION \
 && cd /tmp && curl -fsSL -O "$BASE/pdfblaze-$ARCH-unknown-linux-gnu" -O "$BASE/SHA256SUMS" \
 && sha256sum --check --ignore-missing SHA256SUMS \
 && install -m 755 "pdfblaze-$ARCH-unknown-linux-gnu" /usr/local/bin/pdfblaze

FROM ruby:3.4-slim   # your application's image
COPY --from=pdfblaze /usr/local/bin/pdfblaze /usr/local/bin/pdfblaze
```

For an Alpine image, fetch `pdfblaze-$ARCH-unknown-linux-musl` instead. Pin the version, so that
every build ships the binary you tested.

### Lay out your templates

Keep everything a PDF may read in one directory, and nothing else in it:

```text
app/pdf/                  ← the base of every document: pdfblaze reads only inside it
├── fonts/                ← font files, given with --font-dir
├── css/print.css         ← <link rel="stylesheet" href="css/print.css">
├── images/logo.png       ← <img src="images/logo.png">
└── (your templates may live elsewhere; only their assets need to be here)
```

> [!IMPORTANT]
> A document can show any file inside its base directory in the PDF. Never use the project
> root, `storage/`, `/tmp` or a directory with `.env` or keys as the base.

Ship your fonts in `fonts/` instead of relying on fonts installed on the server: the PDF is then
the same on a laptop, in CI and in production ([Fonts](fonts.md)).

## 2. One process per document

Render the HTML in your application as usual, then hand it to `pdfblaze render`: `-` reads the
HTML from standard input, `-o -` writes the PDF to standard output, and relative URLs resolve
against the current directory of the process.

**Ruby / Rails**

```ruby
require "open3"

command = ["pdfblaze", "render", "-", "-o", "-", "--font-dir", "fonts", "--time-limit", "20",
           "--memory-budget", "512"]
pdf = Open3.popen3(*command, chdir: Rails.root.join("app/pdf").to_s) do |stdin, stdout, stderr, process|
  out = Thread.new { stdout.binmode.read }
  err = Thread.new { stderr.read }
  stdin.binmode.write(html)
  stdin.close
  unless process.join(30) # --time-limit is checked between steps: keep a hard stop as well
    Process.kill("KILL", process.pid)
    raise "pdfblaze did not finish within 30 s"
  end
  Rails.logger.warn("pdfblaze: #{err.value}") unless err.value.empty?
  raise "the PDF could not be made" unless process.value.success?

  out.value
end
send_data pdf, type: "application/pdf", filename: "invoice.pdf"
```

**Python / Django**

```python
import subprocess

result = subprocess.run(
    ["pdfblaze", "render", "-", "-o", "-", "--font-dir", "fonts", "--time-limit", "20",
     "--memory-budget", "512"],
    input=html.encode(), capture_output=True, cwd="/app/pdf", timeout=30,
)
if result.stderr:
    logger.warning("pdfblaze: %s", result.stderr.decode())
if result.returncode != 0:
    raise RuntimeError("the PDF could not be made")
pdf = result.stdout
```

**Node.js**

```js
import { spawn } from "node:child_process";

function renderPdf(html) {
  return new Promise((resolve, reject) => {
    const child = spawn("pdfblaze",
      ["render", "-", "-o", "-", "--font-dir", "fonts", "--time-limit", "20", "--memory-budget", "512"],
      { cwd: "/app/pdf", timeout: 30_000, killSignal: "SIGKILL" });
    const out = [], err = [];
    child.stdout.on("data", (chunk) => out.push(chunk));
    child.stderr.on("data", (chunk) => err.push(chunk));
    child.on("error", reject);
    child.on("close", (code) => {
      if (err.length) console.warn(`pdfblaze: ${Buffer.concat(err)}`);
      code === 0 ? resolve(Buffer.concat(out)) : reject(new Error("the PDF could not be made"));
    });
    child.stdin.end(html);
  });
}
```

**Go**

```go
ctx, cancel := context.WithTimeout(ctx, 30*time.Second)
defer cancel()
cmd := exec.CommandContext(ctx, "pdfblaze", "render", "-", "-o", "-", "--font-dir", "fonts",
	"--time-limit", "20", "--memory-budget", "512")
cmd.Dir = "/app/pdf"
cmd.Stdin = strings.NewReader(html)
var stderr bytes.Buffer
cmd.Stderr = &stderr
pdf, err := cmd.Output()
if stderr.Len() > 0 {
	log.Printf("pdfblaze: %s", stderr.String())
}
if err != nil {
	return nil, fmt.Errorf("the PDF could not be made: %w", err)
}
```

Log standard error, and show your users a message of your own: its lines name files and URLs of
your templates. Keep `--time-limit` and the caller's timeout both: the limit stops a render
between steps, and a pathological document can run several times past it before the next one.

Exit code `1` means the document could not be rendered, with the reason on standard error after
`Error:`; exit code `2` means the command line is wrong ([Command line](cli.md#exit-codes)).
Standard error also lists CSS that was ignored and images that were not found, one line each:
log it, or add `--strict` in your tests so that such a template fails.

## 3. A pool of workers for web applications

`pdfblaze worker` stays running and renders one document after another, with its fonts loaded:
a one-page invoice then takes about 1.5 ms instead of about 20 ms. Your application talks to it
through its pipes in the [worker protocol](protocol.md): small binary frames with a JSON header.

You do not need to write that part. Copy the client for your language into your application;
each is one file with the standard library only:

| Language | Client | Check it works |
|---|---|---|
| Ruby, Rails | [examples/worker.rb](../examples/worker.rb) | `ruby examples/worker.rb` |
| Python | [examples/worker.py](../examples/worker.py) | `python3 examples/worker.py` |

Other languages port the same 100 lines: start the process, read the `H` frame, write an `R`
frame, read until `P` or `E` ([protocol.md](protocol.md#frames)).

```ruby
worker = PdfblazeWorker.new("--font-dir", "app/pdf/fonts", "--allow-read", "app/pdf",
                            "--time-limit", "20", "--memory-budget", "512")
pdf = worker.render(html, base: Rails.root.join("app/pdf").to_s)
worker.close
```

One worker renders one document at a time. To render several at once, keep a pool: as many
workers as the requests that may print at the same moment, at most one per processor core. A
worker at rest takes about 20 MB; a document needs about 25 MB for one page and about 85 MB for 120
pages.

**A pool for Rails** (`config/initializers/pdf.rb`), with the client in `lib/pdfblaze_worker.rb`:

```ruby
require Rails.root.join("lib/pdfblaze_worker").to_s

module Pdf
  ROOT = Rails.root.join("app/pdf").to_s
  ARGS = ["--font-dir", "#{ROOT}/fonts", "--allow-read", ROOT, "--time-limit", "20",
          "--memory-budget", "512"].freeze
  POOL = Queue.new
  Integer(ENV.fetch("PDFBLAZE_WORKERS", 2)).times { POOL << nil } # started when first needed

  def self.render(html, **options)
    worker = POOL.pop
    worker ||= PdfblazeWorker.new(*ARGS)
    pdf = worker.render(html, base: ROOT, **options)
    if worker.documents >= 500 || worker.max_rss > 400 * 1024 * 1024
      worker.close # a new one starts small; the start costs 3 to 4 ms
    end
    pdf
  ensure
    # Only a worker that can take the next document goes back. One that was closed, broke, or
    # whose render was cut short (a timeout of the request, too) goes back as nil, and the next
    # document starts a new one.
    POOL << (worker&.alive? ? worker : nil)
  end
end

# In a controller:
#   send_data Pdf.render(render_to_string("invoices/show", layout: "pdf")),
#             type: "application/pdf", filename: "invoice-#{invoice.number}.pdf"
```

The pool starts its workers when they are first needed, so each Puma or Unicorn process (after it
forks) gets its own. A document that fails, such as one that does not meet PDF/A, raises
`PdfblazeWorker::DocumentError` and leaves the worker in the pool; a worker that breaks or stops
answering raises `PdfblazeWorker::WorkerError` and is replaced. The Python client works the same
way: put the workers in a `queue.Queue`, and put one back only if `worker.alive`.

**Never put back a worker whose render was cut short.** When a request times out (Rack::Timeout,
`Timeout.timeout`, a job's timeout) while the worker renders, the PDF it was making is still on
its way through the pipe, and the next request on that worker would read it as its own: one
customer's document handed to another. The clients stop the worker whenever a request ends any
other way than with a PDF or a `DocumentError`, refuse an answer to any request but the one they
sent, and `alive?` (`alive` in Python) then says not to reuse it. A client of your own must do the
same.

Why replace workers after a few hundred documents? The memory a large document needed partly
stays with the process; a new worker starts small. On Linux the worker already returns most of it
after each document ([Restart workers](deployment.md#restart-workers)).

## 4. Large documents in background jobs

A web request should print what takes well under a second: invoices, quotes, receipts, letters.
Print reports of hundreds of pages, statements for every customer, and PDFs that are emailed
anyway in a background job (Sidekiq, GoodJob, Celery, BullMQ), store the PDF (S3 or your
storage), and give the user a link when it is ready. A 2,000-row quote of 119 pages takes about
0.3 s and 85 MB; a batch of 10,000 invoices is a job, not a request.

## Limits and timeouts

Each document can have a memory budget and a time limit; a document that needs more ends with an
error and the worker goes on with the next one ([Limits](cli.md#limits)):

```sh
pdfblaze worker --font-dir fonts --time-limit 20 --memory-budget 1024
```

The clients above also stop a worker that gives no answer for 30 seconds (`timeout:`). Keep both
below the timeout of your web server or load balancer, so that the user sees your error page
rather than a gateway timeout.

## Security

pdfblaze is built to print documents with content from people you do not trust, such as a
customer's name, address or notes in an invoice:

- **No network.** URLs with `http:` and `https:` are never fetched, so a template cannot reach
  your internal services. Images come from the base directory, `data:` URLs or your code
  ([Resources](resources.md)).
- **No scripts.** JavaScript does not run. Draw charts on the server as SVG or images.
- **Files inside the base only.** Nothing outside the base directory (and `--root`) is read.
- **A sandbox on Linux.** On Linux 5.13 and later the process also gives up the network,
  starting programs and writing files at the system level ([Sandbox](cli.md#sandbox)). Give
  workers `--allow-read` with the directory of your assets, as in the pool above.

Escape what users typed into the HTML as you would for a web page (Rails and Django templates do
this by default): pdfblaze stops a template from reaching the network or your files, but text
that becomes markup still changes what the PDF shows.

## Checklist before going live

- [ ] `pdfblaze --version` prints the version you tested, on every server and in the image.
- [ ] The base directory holds only templates' assets: fonts, styles, images.
- [ ] Fonts ship with the application (`--font-dir`); the PDF looks the same on a laptop and on
      the server.
- [ ] A test renders each template with `--strict`, so that CSS pdfblaze ignores or a missing
      image fails the test instead of a customer's PDF.
- [ ] Time limit and client timeout are set, below the web server's timeout.
- [ ] Large reports and batches run in background jobs.
- [ ] Errors are logged with the document's name and pdfblaze's message.
- [ ] The application checks the binary when it boots, such as with `ruby examples/worker.rb`
      run against the installed binary, or one `render` of a tiny page.

## When something goes wrong

| What you see | Why, and what to do |
|---|---|
| `pdfblaze: not found` | The binary is not on the `PATH` of the application's user. Install it to `/usr/local/bin`, or pass the full path (`binary:` in the clients). |
| `Exec format error` | A binary for another processor: `x86_64` on an arm64 server or the other way round. Check `uname -m`. |
| `not found` on Alpine, although the file is there | The glibc binary on a musl system. Use `-unknown-linux-musl`. |
| Text in a different font than on your laptop | The font is installed on your laptop but not shipped. Put it in the font directory and name it in `@font-face` or `font-family`. |
| An image is missing, `resource.not-loaded` on standard error | The file is outside the base directory, the URL is `http(s):`, or `--allow-read` does not include it. |
| `the document took longer than its time limit` | Move the document to a background job, or raise `--time-limit`. |
| The worker's `H` frame says `sandbox: partial` | The kernel or the container refuses part of the sandbox; rendering still works. [Untrusted documents](deployment.md#untrusted-documents) explains. |
| The PDF differs from Chrome | [Troubleshooting](troubleshooting.md) lists the differences and what to do. |

## Next

- [Getting started](getting-started.md): the first PDF on your own machine.
- [Paged media](paged-media.md): page size, margins, headers, footers and page numbers.
- [The PDF](pdf.md): PDF/A, ZUGFeRD and Factur-X invoices, passwords and signatures.
- [Deployment](deployment.md): every platform, worker memory, reproducible PDFs.
- [Worker protocol](protocol.md): every message, for a client of your own.
