# A client of `pdfblaze worker` for Ruby and Rails, with the standard library only.
# Copy this file into your application (lib/pdfblaze_worker.rb) and see docs/server.md.
#
#   worker = PdfblazeWorker.new("--font-dir", "app/pdf/fonts")
#   pdf = worker.render(html, base: Rails.root.join("app/pdf").to_s)
#   worker.close
#
# Run it on its own to check that the binary works: ruby examples/worker.rb

require "json"
require "open3"
require "io/wait"

class PdfblazeWorker
  # The document could not be rendered (its message says why); the worker is fine.
  class DocumentError < StandardError
    attr_reader :diagnostics

    def initialize(message, diagnostics)
      super(message)
      @diagnostics = diagnostics
    end
  end

  # The worker did not answer in time, or broke; it has been stopped.
  class WorkerError < StandardError; end

  attr_reader :documents, :max_rss, :version

  # args: the options of `pdfblaze worker`, such as "--font-dir", "fonts".
  def initialize(*args, binary: "pdfblaze", timeout: 30)
    @timeout = timeout
    @stdin, @stdout, @thread = Open3.popen2(binary, "worker", *args)
    @stdin.binmode
    @stdout.binmode
    type, hello, = read_frame
    raise WorkerError, "not a pdfblaze worker" unless type == "H"
    raise WorkerError, "worker protocol #{hello["protocol"]}, this client speaks 1" unless hello["protocol"] == 1

    @version = hello["version"]
    @documents = 0
    @max_rss = 0
    @id = 0
  end

  # Renders HTML to a PDF and returns its bytes. base is the directory relative URLs resolve
  # against and files are read from; options are the other fields of the request (protocol.md),
  # such as root:, conformance: "3b" or timeLimit: 20_000.
  def render(html, base: nil, **options)
    request("R", { base: base, **options }.compact, [html.to_s])
  end

  # Merges PDFs (strings of bytes) into one.
  def merge(pdfs, **options)
    request("M", { inputs: pdfs.each_index.map { |i| { blob: i } }, **options }, pdfs)
  end

  # Ends the worker: it exits when its input closes.
  def close
    @stdin.close unless @stdin.closed?
    @thread.value
  end

  # Stops a worker that does not answer.
  def kill
    Process.kill("KILL", @thread.pid)
  rescue Errno::ESRCH
    nil
  ensure
    @stdin.close unless @stdin.closed?
    @thread.value
  end

  private

  def request(type, header, blobs)
    @id += 1
    write_frame(type, header.merge(id: @id, html: type == "R" ? 0 : nil).compact, blobs)
    loop do
      type, answer, data = read_frame
      @max_rss = answer["maxRss"] if answer["maxRss"]
      case type
      when "P"
        @documents += 1
        return data.first
      when "E"
        raise DocumentError.new(answer["message"], answer["diagnostics"] || []) if answer["id"]

        raise WorkerError, answer["message"]
      else
        # Only requests with ask, signature or revocation bring other messages.
        kill
        raise WorkerError, "unexpected message #{type.inspect}"
      end
    end
  end

  def write_frame(type, header, blobs)
    blobs = blobs.map { |blob| blob.b }
    header = header.merge(blobs: blobs.map(&:bytesize)) unless blobs.empty?
    json = JSON.generate(header).b
    length = 1 + 4 + json.bytesize + blobs.sum(&:bytesize)
    @stdin.write([length].pack("V"), type, [json.bytesize].pack("V"), json, *blobs)
    @stdin.flush
  rescue Errno::EPIPE, IOError
    kill
    raise WorkerError, "the worker has ended"
  end

  def read_frame
    unless @stdout.wait_readable(@timeout)
      kill
      raise WorkerError, "the worker did not answer within #{@timeout} s"
    end
    length = @stdout.read(4) or raise WorkerError, "the worker has ended"
    frame = @stdout.read(length.unpack1("V"))
    header_length = frame.byteslice(1, 4).unpack1("V")
    header = JSON.parse(frame.byteslice(5, header_length))
    offset = 5 + header_length
    blobs = (header["blobs"] || []).map do |size|
      blob = frame.byteslice(offset, size)
      offset += size
      blob
    end
    [frame.byteslice(0, 1), header, blobs]
  end
end

if $PROGRAM_NAME == __FILE__
  worker = PdfblazeWorker.new(binary: ENV.fetch("PDFBLAZE", "pdfblaze"))
  pdf = worker.render("<!doctype html><title>Check</title><h1>pdfblaze works</h1>")
  raise "not a PDF" unless pdf.start_with?("%PDF-")

  begin
    worker.render("<p>x</p>", conformance: "9z")
    raise "an invalid request was rendered"
  rescue PdfblazeWorker::DocumentError
    nil # the worker goes on after a document error
  end
  merged = worker.merge([pdf, pdf])
  raise "not a PDF" unless merged.start_with?("%PDF-")

  worker.close
  puts "pdfblaze #{worker.version}: #{pdf.bytesize} bytes, merged #{merged.bytesize} bytes, ok"
end
