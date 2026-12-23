# frozen_string_literal: true

require "spec_helper"

describe "Eikomatrix::Qr::Code.from_ascii and .from_matrix" do
  let(:code) { Eikomatrix::Qr.make("HELLO WORLD", error: "M", mask: 0) }

  describe ".from_ascii" do
    it "rebuilds a QR Code from its ASCII grid" do
      rebuilt = Eikomatrix::Qr::Code.from_ascii(fixture_text("hello_world_ec_m_mask0.txt"))

      expect(rebuilt.kind).to eq(:qr)
      expect(rebuilt.version).to eq(1)
      expect(rebuilt.error_level).to eq("M")
      expect(rebuilt.mask).to eq(0)
      expect(rebuilt.width).to eq(21)
      expect(rebuilt.height).to eq(21)
      expect(rebuilt.quiet_zone).to eq(4)
      expect(rebuilt.decode.text).to eq("HELLO WORLD")
    end

    it "round-trips the ASCII grid through to_ascii" do
      rebuilt = Eikomatrix::Qr::Code.from_ascii(code.to_ascii)

      expect(rebuilt.to_ascii).to eq(code.to_ascii)
      expect(rebuilt.matrix).to eq(code.matrix)
    end

    it "reads a Micro QR Code grid" do
      rebuilt = Eikomatrix::Qr::Code.from_ascii(fixture_text("micro_m2_l_12345.txt"))

      expect(rebuilt.kind).to eq(:micro_qr)
      expect(rebuilt.version).to eq(2)
      expect(rebuilt.error_level).to eq("L")
      expect(rebuilt.decode.text).to eq("12345")
    end

    it "reads an rMQR grid" do
      rmqr = Eikomatrix::Qr.make_rmqr("HELLO", error: "M")
      rebuilt = Eikomatrix::Qr::Code.from_ascii(rmqr.to_ascii)

      expect(rebuilt.kind).to eq(:rmqr)
      expect(rebuilt.decode.text).to eq("HELLO")
    end

    it "tolerates CRLF line endings and trailing blank lines" do
      text = "#{code.to_ascii.gsub("\n", "\r\n")}\r\n\r\n"
      rebuilt = Eikomatrix::Qr::Code.from_ascii(text)

      expect(rebuilt.decode.text).to eq("HELLO WORLD")
    end

    it "raises Eikomatrix::Qr::Error when the grid has no readable format information" do
      all_light = ((["#{'.' * 21}\n"] * 21).join)

      expect { Eikomatrix::Qr::Code.from_ascii(all_light) }
        .to raise_error(Eikomatrix::Qr::Error, /format information/)
    end

    it "raises ArgumentError for a malformed grid" do
      expect { Eikomatrix::Qr::Code.from_ascii("") }.to raise_error(ArgumentError, /empty/)
      expect { Eikomatrix::Qr::Code.from_ascii("###\n#.\n") }
        .to raise_error(ArgumentError, /line 2: expected 3 modules, got 2/)
      expect { Eikomatrix::Qr::Code.from_ascii("#x\n..\n") }
        .to raise_error(ArgumentError, /expected '#' or '.'/)
    end

    it "raises Eikomatrix::Qr::Error when the extent matches no symbol family" do
      expect { Eikomatrix::Qr::Code.from_ascii("#..\n#..\n") }
        .to raise_error(Eikomatrix::Qr::Error, /matches no supported QR symbol family/)
    end
  end

  describe ".from_matrix" do
    it "rebuilds a symbol from the rows of booleans" do
      rebuilt = Eikomatrix::Qr::Code.from_matrix(code.matrix)

      expect(rebuilt.kind).to eq(:qr)
      expect(rebuilt.version).to eq(1)
      expect(rebuilt.error_level).to eq("M")
      expect(rebuilt.mask).to eq(0)
      expect(rebuilt.decode.text).to eq("HELLO WORLD")
      expect(rebuilt.matrix).to eq(code.matrix)
    end

    it "is also available on the Qr module" do
      rebuilt = Eikomatrix::Qr.from_matrix(code.matrix)

      expect(rebuilt.decode.text).to eq("HELLO WORLD")
    end

    it "rejects non-boolean cells, ragged rows and non-arrays" do
      expect { Eikomatrix::Qr::Code.from_matrix([[true, 1]]) }
        .to raise_error(TypeError, /must be true or false/)
      expect { Eikomatrix::Qr::Code.from_matrix("not a matrix") }
        .to raise_error(TypeError, /Array of rows/)
      expect { Eikomatrix::Qr::Code.from_matrix([[true, false], [true]]) }
        .to raise_error(ArgumentError, /same length/)
      expect { Eikomatrix::Qr::Code.from_matrix([]) }
        .to raise_error(ArgumentError, /at least one row/)
    end
  end
end
