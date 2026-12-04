"""A client of `pdfblaze worker` for Python 3.8+, with the standard library only.

Copy this file into your application and see docs/server.md.

    worker = PdfblazeWorker("--font-dir", "pdf/fonts")
    pdf = worker.render(html, base="/app/pdf")
    worker.close()

Run it on its own to check that the binary works: python3 examples/worker.py
"""

import json
import os
import selectors
import struct
import subprocess


class DocumentError(Exception):
    """The document could not be rendered (the message says why); the worker is fine."""

    def __init__(self, message, diagnostics):
        super().__init__(message)
        self.diagnostics = diagnostics


class WorkerError(Exception):
    """The worker did not answer in time, or broke; it has been stopped."""


class PdfblazeWorker:
    def __init__(self, *args, binary="pdfblaze", timeout=30.0):
        """args: the options of `pdfblaze worker`, such as "--font-dir", "fonts"."""
        self.timeout = timeout
        self.process = subprocess.Popen([binary, "worker", *args], stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE)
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
        if not self.process.stdin.closed:
            self.process.stdin.close()
        return self.process.wait()

    def kill(self):
        """Stops a worker that does not answer."""
        self.process.kill()
        self.close()

    def _request(self, kind, header, blobs):
        self._id += 1
        header["id"] = self._id
        self._write_frame(kind, header, blobs)
        kind, answer, data = self._read_frame()
        self.max_rss = answer.get("maxRss", self.max_rss)
        if kind == "P":
            self.documents += 1
            return data[0]
        if kind == "E" and "id" in answer:
            raise DocumentError(answer["message"], answer.get("diagnostics", []))
        self.kill()
        # Only requests with ask, signature or revocation bring other messages.
        raise WorkerError(answer.get("message", f"unexpected message {kind!r}"))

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

    def _read_exactly(self, size):
        data = self.process.stdout.read(size)
        if len(data) != size:
            self.kill()
            raise WorkerError("the worker has ended")
        return data

    def _read_frame(self):
        with selectors.DefaultSelector() as selector:
            selector.register(self.process.stdout, selectors.EVENT_READ)
            if not selector.select(self.timeout):
                self.kill()
                raise WorkerError(f"the worker did not answer within {self.timeout} s")
        (length,) = struct.unpack("<I", self._read_exactly(4))
        frame = self._read_exactly(length)
        (header_length,) = struct.unpack("<I", frame[1:5])
        header = json.loads(frame[5:5 + header_length])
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
    worker.close()
    print(f"pdfblaze {worker.version}: {len(pdf)} bytes, merged {len(merged)} bytes, ok")
