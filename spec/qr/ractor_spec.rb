# frozen_string_literal: true

require "spec_helper"

# The extension declares itself Ractor-safe (rb_ext_ractor_safe) in its init:
# every method it defines is a pure function over its arguments or over the
# owned, immutable Rust struct behind its typed data, so a worker Ractor can
# only touch values it built itself. A `Ractor.new` block cannot reference the
# enclosing example, so the module is spelled out inside every block.
RSpec.describe "Eikomatrix::Qr Ractor safety" do
  it "encodes a symbol in a worker Ractor" do
    expect(ractor_result(Ractor.new { Eikomatrix::Qr.make("HELLO").width })).to eq(21)
  end

  it "builds a Code through the class entry point in a worker Ractor" do
    expect(ractor_result(Ractor.new { Eikomatrix::Qr::Code.make("HELLO").kind })).to eq(:qr)
  end

  it "encodes the symbol family variants in a worker Ractor" do
    kinds = ractor_result(Ractor.new do
      [Eikomatrix::Qr.make_micro("12345").kind,
       Eikomatrix::Qr.make_rmqr("HELLO").kind,
       Eikomatrix::Qr.make_structured("HELLO WORLD", 2).size]
    end)

    expect(kinds).to eq([:micro_qr, :rmqr, 2])
  end

  it "reads a symbol built in the worker Ractor" do
    readings = ractor_result(Ractor.new do
      code = Eikomatrix::Qr.make("HELLO", error: "m", mask: 0)
      [code.version, code.width, code.height, code.error_level, code.mask,
       code.quiet_zone, code.matrix.size, code.dark?(0, 0), code.to_ascii.lines.size]
    end)

    expect(readings).to eq([1, 21, 21, "M", 0, 4, 21, true, 21])
  end

  it "decodes in a worker Ractor" do
    payload = ractor_result(Ractor.new do
      result = Eikomatrix::Qr.make("https://example.org").decode
      [result.text, result.segments.map(&:mode)]
    end)

    expect(payload).to eq(["https://example.org", [:byte]])
  end

  it "projects SVG and PNG in a worker Ractor" do
    projections = ractor_result(Ractor.new do
      code = Eikomatrix::Qr.make("HELLO")
      [code.svg.start_with?("<svg"), png_dimensions(code.png)]
    end)

    # 21 modules plus the 4-module quiet zone on each side, at the default scale 4.
    expect(projections).to eq([true, [116, 116]])
  end

  it "builds a symbol from a grid passed in from the main Ractor" do
    ascii = Eikomatrix::Qr.make("HELLO").to_ascii

    expect(ractor_result(Ractor.new(ascii) { |grid| Eikomatrix::Qr::Code.from_ascii(grid).decode.text }))
      .to eq("HELLO")
  end

  it "encodes segments in a worker Ractor" do
    modes = ractor_result(Ractor.new do
      segments = [Eikomatrix::Qr::Segment.numeric("12345"), Eikomatrix::Qr::Segment.byte("HELLO")]
      Eikomatrix::Qr.make_segments(segments).decode.segments.map(&:mode)
    end)

    expect(modes).to eq([:numeric, :byte])
  end

  it "raises Eikomatrix::Qr::Error in a worker Ractor" do
    message = ractor_result(Ractor.new do
      begin
        Eikomatrix::Qr.make("x", version: 0)
        nil
      rescue Eikomatrix::Qr::Error => e
        e.message
      end
    end)

    expect(message).to eq("invalid version 0")
  end
end
