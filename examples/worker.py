"""A client of `pdfblaze worker` for Python 3.8+, with the standard library only.

Copy this file into your application and see docs/server.md.

    worker = PdfblazeWorker("--font-dir", "pdf/fonts", "--allow-read", "/app/pdf",
                            "--time-limit", "20", "--memory-budget", "512")
    pdf = worker.render(html, base="/app/pdf")
    worker.close()

A render that ends any other way than with a PDF or a DocumentError (a timeout or an interrupt of
the caller included) stops the worker: check `alive` before reusing one.

Run it on its own to check that the binary works: python3 examples/worker.py
"""

import json
import os
import selectors
import struct
import subprocess
import time


class DocumentError(Exception):
    """The document could not be rendered (the message says why); the worker is fine."""

    def __init__(self, message, diagnostics):
        super().__init__(message)
        self.diagnostics = diagnostics


class WorkerError(Exception):
    """The worker did not answer in time, answered something else, or broke; it has been
    stopped."""


class PdfblazeWorker:
    def __init__(self, *args, binary="pdfblaze", timeout=30.0):
        """args: the options of `pdfblaze worker`, such as "--font-dir", "fonts"."""
        self.timeout = timeout
        self.process = subprocess.Popen([binary, "worker", *args], stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, bufsize=0)
        self.alive = True
        kind, hello, _ = self._read_frame()
        if kind != "H":
            raise WorkerError("not a pdfblaze worker")
        if hello.get("protocol") != 1:
            raise WorkerError(f"worker protocol {hello.get('protocol')}, this client speaks 1")
        self.version = hello.get("version")
        self.documents = 0
        self.max_rss = 0
        self._id = 0

    def render(self, html, base=None, **options):
        """Renders HTML to PDF bytes. base is the directory relative URLs resolve against and
        files are read from; options are the other fields of the request (protocol.md), such as
        root="/app", conformance="3b" or timeLimit=20000."""
        header = dict(options, html=0)
        if base is not None:
            header["base"] = str(base)
        data = html.encode() if isinstance(html, str) else html
        return self._request("R", header, [data])

    def merge(self, pdfs, **options):
        """Merges PDFs (bytes) into one."""
        return self._request("M", dict(options, inputs=[{"blob": i} for i in range(len(pdfs))]),
                             list(pdfs))

    def close(self):
        """Ends the worker: it exits when its input closes."""
        self.alive = False
        if not self.process.stdin.closed:
            self.process.stdin.close()
        return self.process.wait()

    def kill(self):
        """Stops a worker that does not answer."""
        self.alive = False
        self.process.kill()
        self.close()

    def _request(self, kind, header, blobs):
        if not self.alive:
            raise WorkerError("the worker has been stopped")
        self._id += 1
        header["id"] = self._id
        try:
            self._write_frame(kind, header, blobs)
            kind, answer, data = self._read_frame()
            self.max_rss = answer.get("maxRss", self.max_rss)
            # An answer to another request means the worker is out of step: never hand it on.
            if kind == "E" and "id" not in answer:
                raise WorkerError(answer.get("message", "the worker failed"))
            if answer.get("id") != self._id:
                raise WorkerError(f"answer {answer.get('id')!r} to request {self._id}")
            if kind == "P":
                self.documents += 1
                return data[0]
            if kind == "E":
                raise DocumentError(answer["message"], answer.get("diagnostics", []))
            # Only requests with ask, signature or revocation bring other messages.
            raise WorkerError(f"unexpected message {kind!r}")
        except DocumentError:
            raise
        except BaseException:
            # Whatever ended the request (a timeout or interrupt of the caller too) may leave its
            # answer unread in the pipe, where the next request would take it for its own.
            self.kill()
            raise

    def _write_frame(self, kind, header, blobs):
        if blobs:
            header["blobs"] = [len(blob) for blob in blobs]
        data = json.dumps(header).encode()
        length = 1 + 4 + len(data) + sum(len(blob) for blob in blobs)
        try:
            self.process.stdin.write(struct.pack("<I", length) + kind.encode()
                                     + struct.pack("<I", len(data)) + data)
            for blob in blobs:
                self.process.stdin.write(blob)
            self.process.stdin.flush()
        except (BrokenPipeError, ValueError):
            self.kill()
            raise WorkerError("the worker has ended")

    def _read_exactly(self, size, deadline):
        """size bytes of the worker's output, all of them before the deadline."""
        data = bytearray()
        with selectors.DefaultSelector() as selector:
            selector.register(self.process.stdout, selectors.EVENT_READ)
            while len(data) < size:
                left = deadline - time.monotonic()
                if left <= 0 or not selector.select(left):
                    self.kill()
                    raise WorkerError(f"the worker did not answer within {self.timeout} s")
                chunk = self.process.stdout.read(min(size - len(data), 1 << 20))
                if not chunk:
                    self.kill()
                    raise WorkerError("the worker has ended")
                data += chunk
        return bytes(data)

    def _read_frame(self):
        deadline = time.monotonic() + self.timeout
        (length,) = struct.unpack("<I", self._read_exactly(4, deadline))
        frame = self._read_exactly(length, deadline)
        try:
            (header_length,) = struct.unpack("<I", frame[1:5])
            header = json.loads(frame[5:5 + header_length])
        except (struct.error, ValueError):
            self.kill()
            raise WorkerError("the worker sent a broken frame")
        offset, blobs = 5 + header_length, []
        for size in header.get("blobs", []):
            blobs.append(frame[offset:offset + size])
            offset += size
        return frame[:1].decode(), header, blobs


if __name__ == "__main__":
    worker = PdfblazeWorker(binary=os.environ.get("PDFBLAZE", "pdfblaze"))
    pdf = worker.render("<!doctype html><title>Check</title><h1>pdfblaze works</h1>")
    assert pdf.startswith(b"%PDF-"), "not a PDF"
    try:
        worker.render("<p>x</p>", conformance="9z")
        raise AssertionError("an invalid request was rendered")
    except DocumentError:
        pass  # the worker goes on after a document error
    merged = worker.merge([pdf, pdf])
    assert merged.startswith(b"%PDF-"), "not a PDF"

    # A render the caller gives up on stops the worker, so its late answer reaches no one.
    import signal

    def give_up(*_):
        raise TimeoutError

    signal.signal(signal.SIGALRM, give_up)
    signal.setitimer(signal.ITIMER_REAL, 0.01)
    try:
        worker.render("<table>" + "<tr><td>row</td></tr>" * 20000 + "</table>")
    except TimeoutError:
        pass
    signal.setitimer(signal.ITIMER_REAL, 0)
    assert not worker.alive, "an interrupted worker is still in use"

    worker = PdfblazeWorker(binary=os.environ.get("PDFBLAZE", "pdfblaze"))
    assert worker.render("<p>next</p>").startswith(b"%PDF-"), "not a PDF"
    worker.close()
    print(f"pdfblaze {worker.version}: {len(pdf)} bytes, merged {len(merged)} bytes, ok")
