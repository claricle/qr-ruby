# frozen_string_literal: true

require "spec_helper"

describe Qr do
  describe ".make" do
    it "encodes a QR Code with the default options (EC level M)" do
      code = described_class.make("HELLO WORLD")

      expect(code).to be_a(Qr::Code)
      expect(code.kind).to eq(:qr)
      expect(code.version).to eq(1)
      expect(code.width).to eq(21)
      expect(code.height).to eq(21)
      expect(code.error_level).to eq("M")
      expect(code.mask).to be_between(0, 7)
      expect(code.quiet_zone).to eq(4)
    end

    it "matches the qr-core reference matrix for HELLO WORLD at EC M, mask 0" do
      code = described_class.make("HELLO WORLD", error: "M", mask: 0)

      expect(code.mask).to eq(0)
      expect(code.version).to eq(1)
      expect(code.width).to eq(21)
      expect(code.to_ascii).to eq(fixture_text("hello_world_ec_m_mask0.txt"))
    end

    it "selects mask 0 for HELLO WORLD by default" do
      expect(described_class.make("HELLO WORLD").mask).to eq(0)
      expect(described_class.make("HELLO WORLD").to_ascii)
        .to eq(fixture_text("hello_world_ec_m_mask0.txt"))
    end

    it "accepts the error correction level case-insensitively and as a Symbol" do
      expect(described_class.make("HELLO WORLD", error: "l").error_level).to eq("L")
      expect(described_class.make("HELLO WORLD", error: :q).error_level).to eq("Q")
      expect(described_class.make("HELLO WORLD", error: :H).error_level).to eq("H")
    end

    it "treats a nil error option as the default level M" do
      expect(described_class.make("HELLO WORLD", error: nil).error_level).to eq("M")
    end

    it "honours a fixed version" do
      code = described_class.make("HELLO WORLD", version: 2)

      expect(code.version).to eq(2)
      expect(code.width).to eq(25)
      expect(code.height).to eq(25)
    end

    it "honours a fixed mask" do
      (0..7).each do |mask|
        expect(described_class.make("HELLO WORLD", mask: mask).mask).to eq(mask)
      end
    end

    it "signals a character set with an ECI assignment number" do
      code = described_class.make("HELLO WORLD", eci: 26)

      expect(code.kind).to eq(:qr)
      expect(code.width).to be >= 21
    end

    it "picks the smallest version that fits longer data" do
      expect(described_class.make("A" * 100).version).to be > 1
    end

    it "encodes UTF-8 text" do
      code = described_class.make("日本語のテキスト")

      expect(code.to_ascii.lines.size).to eq(code.height)
    end

    it "is also available as Qr::Code.make" do
      code = Qr::Code.make("HELLO WORLD")

      expect(code).to be_a(Qr::Code)
      expect(code.to_ascii).to eq(described_class.make("HELLO WORLD").to_ascii)
    end
  end

  describe ".make_micro" do
    it "encodes a Micro QR Code with the smallest fitting version" do
      code = described_class.make_micro("12345")

      expect(code.kind).to eq(:micro_qr)
      expect(code.version).to eq(1)
      expect(code.width).to eq(11)
      expect(code.height).to eq(11)
      expect(code.error_level).to be_nil # M1 has no error correction
      expect(code.quiet_zone).to eq(2)
    end

    it "honours a fixed version and error correction level" do
      code = described_class.make_micro("12345", version: 2, error: "l")

      expect(code.version).to eq(2)
      expect(code.width).to eq(13)
      expect(code.height).to eq(13)
      expect(code.error_level).to eq("L")
      expect(code.to_ascii).to eq(fixture_text("micro_m2_l_12345.txt"))
    end

    it "honours a fixed mask" do
      code = described_class.make_micro("12345", version: 2, error: "L", mask: 3)

      expect(code.mask).to eq(3)
    end

    it "is also available as Qr::Code.make_micro" do
      expect(Qr::Code.make_micro("12345").kind).to eq(:micro_qr)
    end

    it "raises Qr::Error for an error level unavailable at the fixed version" do
      expect do
        described_class.make_micro("12345", version: 1, error: "L")
      end.to raise_error(Qr::Error, /not available for Micro QR M1/)
    end
  end

  describe "error reporting" do
    it "defines Qr::Error as a StandardError subclass" do
      expect(Qr::Error).to be < StandardError
    end

    it "raises Qr::Error when the requested version is invalid" do
      expect { described_class.make("x", version: 0) }
        .to raise_error(Qr::Error, "invalid version 0")
      expect { described_class.make("x", version: 41) }
        .to raise_error(Qr::Error, "invalid version 41")
      expect { described_class.make("x", version: 300) }
        .to raise_error(Qr::Error, "invalid version 300")
    end

    it "raises Qr::Error when the requested mask is invalid" do
      expect { described_class.make("x", mask: 8) }
        .to raise_error(Qr::Error, "invalid mask 8")
    end

    it "raises Qr::Error when the data does not fit" do
      expect { described_class.make("A" * 100, version: 1) }
        .to raise_error(Qr::Error, "data does not fit into the symbol")
    end

    it "raises Qr::Error for an unknown error correction level" do
      expect { described_class.make("x", error: "Z") }
        .to raise_error(Qr::Error, /unknown error correction level/)
    end

    it "raises Qr::Error for an invalid ECI assignment number" do
      expect { described_class.make("x", eci: 1_000_000) }
        .to raise_error(Qr::Error, "invalid ECI assignment number 1000000")
    end

    it "raises TypeError for a non-string text" do
      expect { described_class.make(123) }.to raise_error(TypeError)
    end

    it "raises TypeError for a non-string error level" do
      expect { described_class.make("x", error: 1) }
        .to raise_error(TypeError, /error must be a String or Symbol/)
    end

    it "raises TypeError for a non-integer version" do
      expect { described_class.make("x", version: "1") }
        .to raise_error(TypeError, /version must be an Integer/)
    end

    it "raises ArgumentError for an unknown keyword" do
      expect { described_class.make("x", bogus: 1) }
        .to raise_error(ArgumentError, /unknown keyword/)
    end

    it "raises ArgumentError when the text is missing" do
      expect { described_class.make }.to raise_error(ArgumentError)
    end
  end
end
