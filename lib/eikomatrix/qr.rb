# frozen_string_literal: true

# Eikomatrix::Qr — Ruby bindings for the `eikomatrix-qr` QR Code (ISO/IEC 18004, ISO/IEC 23941)
# encoder and decoder.
#
#   require "eikomatrix/qr"
#
#   code = Eikomatrix::Qr.make("https://example.org", error: "h")
#   code.version   # => 2
#   code.width     # => 25
#   code.matrix    # => array of rows of booleans (true = dark)
#   code.svg       # => "<svg ..."
#   code.png       # => PNG bytes (ASCII-8BIT)
#
#   decoded = code.decode
#   decoded.text              # => "https://example.org"
#   decoded.segments          # => [Eikomatrix::Qr::Segment, ...] (#mode, #text, #bytes)
#   decoded.structured_append # => Eikomatrix::Qr::StructuredAppend or nil
#
# Eikomatrix::Qr.make_micro encodes Micro QR Code; Eikomatrix::Qr.make_rmqr encodes rMQR
# (ISO/IEC 23941); Eikomatrix::Qr.make_structured splits text across a Structured Append
# sequence and returns an Array of Eikomatrix::Qr::Code.
#
# Segment-mode encoding takes an explicit segment list instead of automatic
# mode selection: Eikomatrix::Qr.make_segments, Eikomatrix::Qr.make_micro_segments and
# Eikomatrix::Qr.make_rmqr_segments over Eikomatrix::Qr::Segment.numeric / .alphanumeric / .byte /
# .kanji / .hanzi.
#
#   code = Eikomatrix::Qr.make_segments([Eikomatrix::Qr::Segment.numeric("12345"),
#                            Eikomatrix::Qr::Segment.byte("HELLO")])
#
# A symbol can also be rebuilt from its module grid: Eikomatrix::Qr::Code.from_matrix
# takes an Array of rows of booleans (as #matrix returns) and
# Eikomatrix::Qr::Code.from_ascii the "#" / "." ASCII grid #to_ascii emits; the
# symbol family, version, error-correction level and mask are read back from
# the grid's format and version information.
#
#   code = Eikomatrix::Qr::Code.from_ascii(File.read("symbol.txt"))
#   code.decode.text  # => the payload
#
# The native extension (lib/eikomatrix/qr/qr_ruby) defines these functions and the
# Eikomatrix::Qr::Code, Eikomatrix::Qr::Decoded, Eikomatrix::Qr::Segment, Eikomatrix::Qr::StructuredAppend and Eikomatrix::Qr::Error
# classes.
module Eikomatrix
  module Qr
    autoload :VERSION, "eikomatrix/qr/version"
  end
end

# Platform gems carry one precompiled extension per Ruby ABI under
# lib/eikomatrix/qr/<major>.<minor>/; a source checkout has it at lib/eikomatrix/qr/qr_ruby.
ruby_abi = RUBY_VERSION.split(".").take(2).join(".")
begin
  require "eikomatrix/qr/#{ruby_abi}/qr_ruby"
rescue LoadError
  require "eikomatrix/qr/qr_ruby"
end
