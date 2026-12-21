# frozen_string_literal: true

require "spec_helper"

describe Eikomatrix::Qr do
  describe ".make" do
    it "encodes a QR Code with the default options (EC level M)" do
      code = described_class.make("HELLO WORLD")

      expect(code).to be_a(Eikomatrix::Qr::Code)
      expect(code.kind).to eq(:qr)
      expect(code.version).to eq(1)
      expect(code.width).to eq(21)
      expect(code.height).to eq(21)
      expect(code.error_level).to eq("M")
      expect(code.mask).to be_between(0, 7)
      expect(code.quiet_zone).to eq(4)
    end

    it "matches the eikomatrix-qr reference matrix for HELLO WORLD at EC M, mask 0" do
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

    it "is also available as Eikomatrix::Qr::Code.make" do
      code = Eikomatrix::Qr::Code.make("HELLO WORLD")

      expect(code).to be_a(Eikomatrix::Qr::Code)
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

    it "is also available as Eikomatrix::Qr::Code.make_micro" do
      expect(Eikomatrix::Qr::Code.make_micro("12345").kind).to eq(:micro_qr)
    end

    it "raises Eikomatrix::Qr::Error for an error level unavailable at the fixed version" do
      expect do
        described_class.make_micro("12345", version: 1, error: "L")
      end.to raise_error(Eikomatrix::Qr::Error, /not available for Micro QR M1/)
    end
  end

  describe "FNC1" do
    it "applies FNC1 in first position" do
      decoded = described_class.make("HELLO WORLD", fnc1: :first).decode

      expect(decoded.fnc1).to eq("first")
      expect(decoded.text).to eq("HELLO WORLD")
    end

    it "applies FNC1 in second position with a two-digit Application Indicator" do
      decoded = described_class.make("https://example.org", fnc1: "12").decode

      expect(decoded.fnc1).to eq("12")
      expect(decoded.text).to eq("12https://example.org")
    end

    it "applies FNC1 in second position with a letter Application Indicator" do
      decoded = described_class.make("https://example.org", fnc1: "A").decode

      expect(decoded.fnc1).to eq("A")
      expect(decoded.text).to eq("Ahttps://example.org")
    end

    it "rejects malformed Application Indicators" do
      ["5", "123", "ABC"].each do |bad|
        expect { described_class.make("x", fnc1: bad) }
          .to raise_error(ArgumentError, /fnc1 must be/)
      end
    end
  end

  describe ".make_rmqr" do
    it "encodes an rMQR symbol in the smallest fitting size" do
      code = described_class.make_rmqr("HELLO")

      expect(code).to be_a(Eikomatrix::Qr::Code)
      expect(code.kind).to eq(:rmqr)
      expect(code.width).to eq(27)
      expect(code.height).to eq(11)
      expect(code.version).to eq(10)
      expect(code.error_level).to eq("M")
    end

    it "honours a fixed size by name or as [height, width]" do
      by_name = described_class.make_rmqr("HELLO", size: "R7x43")
      by_dims = described_class.make_rmqr("HELLO", size: [7, 43])

      expect([by_name.width, by_name.height]).to eq([43, 7])
      expect([by_dims.width, by_dims.height]).to eq([43, 7])
      expect(by_name.version).to eq(0)
      expect(by_name.to_ascii).to eq(by_dims.to_ascii)
    end

    it "accepts a size name case-insensitively" do
      expect(described_class.make_rmqr("HELLO", size: "r7x43").width).to eq(43)
    end

    it "honours the error correction level" do
      code = described_class.make_rmqr("HELLO", error: "h")

      expect(code.error_level).to eq("H")
    end

    it "signals an ECI assignment number" do
      expect(described_class.make_rmqr("HELLO", eci: 26).decode.eci).to eq(26)
    end

    it "applies FNC1" do
      expect(described_class.make_rmqr("HELLO", fnc1: :first).decode.fnc1).to eq("first")
    end

    it "round-trips through #decode" do
      decoded = described_class.make_rmqr("HELLO").decode

      expect(decoded.text).to eq("HELLO")
      expect(decoded.segments.map { |s| [s.mode, s.text] }).to eq([[:alphanumeric, "HELLO"]])
    end

    it "raises Eikomatrix::Qr::Error for an error level rMQR does not support" do
      expect { described_class.make_rmqr("HELLO", error: "l") }
        .to raise_error(Eikomatrix::Qr::Error, /rMQR supports error-correction levels M and H only/)
    end

    it "raises Eikomatrix::Qr::Error when the data does not fit" do
      expect { described_class.make_rmqr("A" * 500) }
        .to raise_error(Eikomatrix::Qr::Error, "data does not fit into the symbol")
    end

    it "raises ArgumentError for an unknown size" do
      expect { described_class.make_rmqr("HELLO", size: "R9x10") }
        .to raise_error(ArgumentError, /unknown rMQR size/)
      expect { described_class.make_rmqr("HELLO", size: [7, 43, 1]) }
        .to raise_error(ArgumentError, /size must be \[height, width\]/)
    end

    it "is also available as Eikomatrix::Qr::Code.make_rmqr" do
      expect(Eikomatrix::Qr::Code.make_rmqr("HELLO").kind).to eq(:rmqr)
    end
  end

  describe ".make_structured" do
    it "splits the text across the requested number of symbols" do
      codes = described_class.make_structured("HELLO WORLD", 2)

      expect(codes).to all(be_a(Eikomatrix::Qr::Code))
      expect(codes.map(&:kind)).to eq([:qr, :qr])
      expect(codes.map { |code| code.decode.text }).to eq(["HELLO ", "WORLD"])
    end

    it "carries the Structured Append header in every symbol" do
      codes = described_class.make_structured("HELLO WORLD", 2)
      headers = codes.map { |code| code.decode.structured_append }

      expect(headers).to all(be_a(Eikomatrix::Qr::StructuredAppend))
      expect(headers.map(&:index)).to eq([0, 1])
      expect(headers.map(&:total)).to eq([2, 2])
      expect(headers.map(&:parity)).to eq([32, 32])
    end

    it "accepts a single symbol" do
      codes = described_class.make_structured("HELLO", 1)

      expect(codes.size).to eq(1)
      expect(codes.first.decode.text).to eq("HELLO")
      expect(codes.first.decode.structured_append.total).to eq(1)
    end

    it "honours the encoding options" do
      codes = described_class.make_structured("HELLO WORLD", 2, error: "h", eci: 26)
      decoded = codes.first.decode

      expect(codes.first.error_level).to eq("H")
      expect(decoded.eci).to eq(26)
      expect(decoded.structured_append.total).to eq(2)
    end

    it "raises Eikomatrix::Qr::Error for a symbol count outside 1..16" do
      expect { described_class.make_structured("x", 0) }
        .to raise_error(Eikomatrix::Qr::Error, /symbol count 0 is outside 1\.\.=16/)
      expect { described_class.make_structured("x", 17) }
        .to raise_error(Eikomatrix::Qr::Error, /symbol count 17 is outside 1\.\.=16/)
    end

    it "raises Eikomatrix::Qr::Error when the data does not fit the fixed version" do
      expect { described_class.make_structured("A" * 100, 2, version: 1) }
        .to raise_error(Eikomatrix::Qr::Error, "data does not fit into the symbol")
    end

    it "is also available as Eikomatrix::Qr::Code.make_structured" do
      expect(Eikomatrix::Qr::Code.make_structured("HELLO", 1).size).to eq(1)
    end
  end

  describe "Eikomatrix::Qr::Code#decode" do
    it "decodes a QR Code back to its text and segments" do
      decoded = described_class.make("HELLO WORLD").decode

      expect(decoded).to be_a(Eikomatrix::Qr::Decoded)
      expect(decoded.text).to eq("HELLO WORLD")
      expect(decoded.eci).to be_nil
      expect(decoded.fnc1).to be_nil
      expect(decoded.structured_append).to be_nil
      expect(decoded.segments).to all(be_a(Eikomatrix::Qr::Segment))
      expect(decoded.segments.size).to eq(1)
      expect(decoded.segments.first.mode).to eq(:alphanumeric)
      expect(decoded.segments.first.text).to eq("HELLO WORLD")
    end

    it "decodes a Micro QR Code" do
      decoded = described_class.make_micro("12345").decode

      expect(decoded.text).to eq("12345")
      expect(decoded.segments.map { |s| [s.mode, s.text] }).to eq([[:numeric, "12345"]])
    end

    it "reports the ECI assignment number" do
      expect(described_class.make("HELLO WORLD", eci: 26).decode.eci).to eq(26)
    end

    it "returns byte segments as raw ASCII-8BIT bytes" do
      segment = described_class.make("日本語").decode.segments.first

      expect(segment.mode).to eq(:byte)
      expect(segment.text.encoding).to eq(Encoding::ASCII_8BIT)
      expect(segment.text.bytes).to eq("日本語".bytes)
    end
  end

  describe "segment-mode encoding" do
    describe "Eikomatrix::Qr::Segment constructors" do
      it "builds typed segments with mode, text and bytes accessors" do
        numeric = Eikomatrix::Qr::Segment.numeric("12345")
        expect(numeric.mode).to eq(:numeric)
        expect(numeric.text).to eq("12345")
        expect(numeric.bytes).to eq([49, 50, 51, 52, 53])

        alphanumeric = Eikomatrix::Qr::Segment.alphanumeric("HELLO WORLD")
        expect(alphanumeric.mode).to eq(:alphanumeric)
        expect(alphanumeric.text).to eq("HELLO WORLD")
      end

      it "accepts a String or a byte Array for the byte modes" do
        from_string = Eikomatrix::Qr::Segment.byte("12345")
        from_array = Eikomatrix::Qr::Segment.byte([49, 50, 51, 52, 53])

        expect(from_string.mode).to eq(:byte)
        expect(from_string.bytes).to eq([49, 50, 51, 52, 53])
        expect(from_array.bytes).to eq([49, 50, 51, 52, 53])

        kanji = Eikomatrix::Qr::Segment.kanji([0x93, 0x5F])
        expect(kanji.mode).to eq(:kanji)
        expect(kanji.bytes).to eq([0x93, 0x5F])
        hanzi = Eikomatrix::Qr::Segment.hanzi("\xB5\xE3".b)
        expect(hanzi.mode).to eq(:hanzi)
        expect(hanzi.bytes).to eq([0xB5, 0xE3])
      end

      it "rejects wrong argument types and byte values" do
        expect { Eikomatrix::Qr::Segment.numeric(123) }.to raise_error(TypeError, /text must be a String/)
        expect { Eikomatrix::Qr::Segment.byte(123) }.to raise_error(TypeError, /bytes must be a String/)
        expect { Eikomatrix::Qr::Segment.byte([256]) }
          .to raise_error(ArgumentError, /bytes must contain Integers in 0\.\.255/)
      end
    end

    describe ".make_segments" do
      it "encodes the segments in the given modes" do
        segments = [Eikomatrix::Qr::Segment.numeric("12345"), Eikomatrix::Qr::Segment.alphanumeric("HELLO")]
        decoded = described_class.make_segments(segments).decode

        expect(decoded.text).to eq("12345HELLO")
        expect(decoded.segments.map(&:mode)).to eq(%i[numeric alphanumeric])
      end

      it "forces a byte segment on numeric-looking text" do
        decoded = described_class.make_segments([Eikomatrix::Qr::Segment.byte("12345")]).decode

        expect(decoded.segments.map(&:mode)).to eq([:byte])
        expect(decoded.segments.first.text.encoding).to eq(Encoding::ASCII_8BIT)
        expect(decoded.segments.first.text).to eq("12345")
      end

      it "encodes Kanji and Hanzi byte pairs" do
        kanji = described_class.make_segments([Eikomatrix::Qr::Segment.kanji([0x93, 0x5F])], version: 1, mask: 0)
        expect(kanji.to_ascii.lines.first).to eq("#######..###..#######\n")
        expect(kanji.decode.segments.map { |s| [s.mode, s.bytes] })
          .to eq([[:kanji, [0x93, 0x5F]]])

        hanzi = described_class.make_segments([Eikomatrix::Qr::Segment.hanzi([0xB5, 0xE3])], version: 1, mask: 0)
        expect(hanzi.to_ascii.lines.first).to eq("#######....#..#######\n")
        expect(hanzi.decode.segments.map(&:mode)).to eq([:hanzi])
      end

      it "honours the encoding options" do
        code = described_class.make_segments([Eikomatrix::Qr::Segment.alphanumeric("HELLO")],
                                             error: "h", eci: 26, fnc1: "first")
        decoded = code.decode

        expect(code.error_level).to eq("H")
        expect(decoded.eci).to eq(26)
        expect(decoded.fnc1).to eq("first")
      end

      it "raises Eikomatrix::Qr::Error for content invalid for the mode" do
        expect { described_class.make_segments([Eikomatrix::Qr::Segment.numeric("12A")]) }
          .to raise_error(Eikomatrix::Qr::Error, /invalid character/)
        expect { described_class.make_segments([Eikomatrix::Qr::Segment.kanji([0x93])]) }
          .to raise_error(Eikomatrix::Qr::Error, /double-byte pairs/)
      end

      it "requires an Array of Eikomatrix::Qr::Segment" do
        expect { described_class.make_segments(["12345"]) }
          .to raise_error(TypeError, /segments\[0\] must be a Eikomatrix::Qr::Segment/)
        expect { described_class.make_segments("12345") }.to raise_error(TypeError)
      end

      it "is also available as Eikomatrix::Qr::Code.make_segments" do
        expect(Eikomatrix::Qr::Code.make_segments([Eikomatrix::Qr::Segment.numeric("12345")]).decode.text).to eq("12345")
      end
    end

    describe ".make_micro_segments" do
      it "encodes a Micro QR symbol from the segments" do
        code = described_class.make_micro_segments([Eikomatrix::Qr::Segment.numeric("12345")])

        expect(code.kind).to eq(:micro_qr)
        expect(code.version).to eq(1)
        expect(code.decode.text).to eq("12345")
      end

      it "raises Eikomatrix::Qr::Error for a mode unavailable at the version" do
        expect do
          described_class.make_micro_segments([Eikomatrix::Qr::Segment.alphanumeric("HELLO")], version: 1)
        end.to raise_error(Eikomatrix::Qr::Error)
      end

      it "is also available as Eikomatrix::Qr::Code.make_micro_segments" do
        expect(Eikomatrix::Qr::Code.make_micro_segments([Eikomatrix::Qr::Segment.numeric("1")]).kind).to eq(:micro_qr)
      end
    end

    describe ".make_rmqr_segments" do
      it "encodes an rMQR symbol from the segments" do
        code = described_class.make_rmqr_segments([Eikomatrix::Qr::Segment.alphanumeric("HELLO")],
                                                  size: "R7x43")

        expect(code.kind).to eq(:rmqr)
        expect([code.width, code.height]).to eq([43, 7])
        expect(code.decode.text).to eq("HELLO")
      end

      it "honours the rMQR options" do
        code = described_class.make_rmqr_segments([Eikomatrix::Qr::Segment.numeric("12345")],
                                                  error: "h", fnc1: :first)

        expect(code.error_level).to eq("H")
        expect(code.decode.fnc1).to eq("first")
      end

      it "raises Eikomatrix::Qr::Error for Hanzi, which rMQR does not have" do
        expect { described_class.make_rmqr_segments([Eikomatrix::Qr::Segment.hanzi([0xB5, 0xE3])]) }
          .to raise_error(Eikomatrix::Qr::Error, /Hanzi mode is not available in rMQR/)
      end

      it "is also available as Eikomatrix::Qr::Code.make_rmqr_segments" do
        expect(Eikomatrix::Qr::Code.make_rmqr_segments([Eikomatrix::Qr::Segment.numeric("1")]).kind).to eq(:rmqr)
      end
    end
  end

  describe "error reporting" do
    it "defines Eikomatrix::Qr::Error as a StandardError subclass" do
      expect(Eikomatrix::Qr::Error).to be < StandardError
    end

    it "raises Eikomatrix::Qr::Error when the requested version is invalid" do
      expect { described_class.make("x", version: 0) }
        .to raise_error(Eikomatrix::Qr::Error, "invalid version 0")
      expect { described_class.make("x", version: 41) }
        .to raise_error(Eikomatrix::Qr::Error, "invalid version 41")
      expect { described_class.make("x", version: 300) }
        .to raise_error(Eikomatrix::Qr::Error, "invalid version 300")
    end

    it "raises Eikomatrix::Qr::Error when the requested mask is invalid" do
      expect { described_class.make("x", mask: 8) }
        .to raise_error(Eikomatrix::Qr::Error, "invalid mask 8")
    end

    it "raises Eikomatrix::Qr::Error when the data does not fit" do
      expect { described_class.make("A" * 100, version: 1) }
        .to raise_error(Eikomatrix::Qr::Error, "data does not fit into the symbol")
    end

    it "raises Eikomatrix::Qr::Error for an unknown error correction level" do
      expect { described_class.make("x", error: "Z") }
        .to raise_error(Eikomatrix::Qr::Error, /unknown error correction level/)
    end

    it "raises Eikomatrix::Qr::Error for an invalid ECI assignment number" do
      expect { described_class.make("x", eci: 1_000_000) }
        .to raise_error(Eikomatrix::Qr::Error, "invalid ECI assignment number 1000000")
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
