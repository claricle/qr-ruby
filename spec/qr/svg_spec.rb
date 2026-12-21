# frozen_string_literal: true

require "spec_helper"

describe Eikomatrix::Qr::Code do
  subject(:code) { Eikomatrix::Qr.make("HELLO WORLD", error: "M", mask: 0) }

  describe "#svg" do
    it "returns an SVG document with the default options" do
      svg = code.svg

      expect(svg).to be_a(String)
      expect(svg).to start_with("<svg")
      expect(svg).to include('xmlns="http://www.w3.org/2000/svg"')
      expect(svg).to include('viewBox="0 0 29 29"') # 21 modules + 2 * 4 quiet zone
      expect(svg).to include('width="32mm"')
      expect(svg).to include('height="32mm"')
      expect(svg).to include('fill="#000000"')
      expect(svg).to include('fill="#ffffff"')
      expect(svg).to end_with("</svg>\n")
    end

    it "matches the eikomatrix-qr reference SVG for HELLO WORLD at EC M, mask 0" do
      expect(code.svg).to eq(fixture_text("hello_world_ec_m_mask0.svg"))
    end

    it "honours size_mm" do
      svg = code.svg(size_mm: 50)

      expect(svg).to include('width="50mm"')
      expect(svg).to include('height="50mm"')
    end

    it "honours border" do
      expect(code.svg(border: 0)).to include('viewBox="0 0 21 21"')
      expect(code.svg(border: 10)).to include('viewBox="0 0 41 41"')
    end

    it "honours dark and light colours" do
      svg = code.svg(dark: "#ff0000", light: "#00ff00")

      expect(svg).to include('fill="#ff0000"')
      expect(svg).to include('fill="#00ff00"')
    end

    it "draws square modules by default" do
      svg = code.svg

      expect(svg).to include("<path ")
      expect(svg).not_to include("<circle")
    end

    it "draws rounded modules" do
      svg = code.svg(shape: :rounded)

      expect(svg).to include('rx="0.2"')
      expect(svg).not_to include("<path ")
    end

    it "draws dot modules" do
      svg = code.svg(shape: "dot")

      expect(svg).to include("<circle ")
      expect(svg).not_to include("<path ")
    end

    it "rejects an unknown shape" do
      expect { code.svg(shape: :triangular) }
        .to raise_error(ArgumentError, /unknown module shape/)
    end

    it "rejects a non-numeric size_mm" do
      expect { code.svg(size_mm: "large") }
        .to raise_error(TypeError, /size_mm must be a Numeric/)
    end

    it "rejects an unknown keyword" do
      expect { code.svg(bogus: 1) }
        .to raise_error(ArgumentError, /unknown keyword/)
    end
  end
end
