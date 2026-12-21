# frozen_string_literal: true

require "spec_helper"

describe Eikomatrix::Qr::Code do
  subject(:code) { Eikomatrix::Qr.make("HELLO WORLD", error: "M", mask: 0) }

  let(:png_signature) { "\x89PNG\r\n\x1a\n".b }

  describe "#png" do
    it "returns a binary (ASCII-8BIT) PNG with the default options" do
      png = code.png

      expect(png.encoding).to eq(Encoding::ASCII_8BIT)
      expect(png.start_with?(png_signature)).to be(true)
      expect(png.include?("IEND".b)).to be(true)
    end

    it "uses 4 px per module and the symbol's quiet zone by default" do
      # (21 modules + 2 * 4 quiet zone) * 4 px
      expect(png_dimensions(code.png)).to eq([116, 116])
    end

    it "honours scale and border" do
      expect(png_dimensions(code.png(scale: 1, border: 0))).to eq([21, 21])
      expect(png_dimensions(code.png(scale: 2, border: 1))).to eq([46, 46])
    end

    it "matches the eikomatrix-qr reference PNG for HELLO WORLD at EC M, mask 0" do
      expect(code.png).to eq(fixture_bytes("hello_world_ec_m_mask0.png"))
    end

    it "accepts RGBA arrays and hex colour strings" do
      default = code.png
      red_blue = code.png(dark: [255, 0, 0, 255], light: "#0000ffff")

      expect(red_blue).not_to eq(default)
      expect(png_dimensions(red_blue)).to eq(png_dimensions(default))
    end

    it "treats 3-component RGB arrays as opaque" do
      expect(code.png(dark: [255, 0, 0], light: [0, 0, 255]))
        .to eq(code.png(dark: [255, 0, 0, 255], light: [0, 0, 255, 255]))
    end

    it "rejects an invalid colour" do
      expect { code.png(dark: [256, 0, 0, 255]) }
        .to raise_error(ArgumentError, /dark components must be Integers in 0..255/)
      expect { code.png(dark: "#12345") }
        .to raise_error(ArgumentError, /dark must be an Array/)
      expect { code.png(light: [1, 2]) }
        .to raise_error(ArgumentError, /light must have 3 or 4 components/)
      expect { code.png(light: :white) }
        .to raise_error(TypeError, /light must be an Array/)
    end

    it "rejects an unknown keyword" do
      expect { code.png(bogus: 1) }
        .to raise_error(ArgumentError, /unknown keyword/)
    end
  end
end
