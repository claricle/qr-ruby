# frozen_string_literal: true

# Qr — Ruby bindings for the `qr-core` QR Code (ISO/IEC 18004, ISO/IEC 23941)
# encoder and decoder.
#
#   require "qr"
#
#   code = Qr.make("https://example.org", error: "h")
#   code.version   # => 2
#   code.width     # => 25
#   code.matrix    # => array of rows of booleans (true = dark)
#   code.svg       # => "<svg ..."
#   code.png       # => PNG bytes (ASCII-8BIT)
#
#   decoded = code.decode
#   decoded.text              # => "https://example.org"
#   decoded.segments          # => [Qr::Segment, ...] (#mode, #text)
#   decoded.structured_append # => Qr::StructuredAppend or nil
#
# Qr.make_micro encodes Micro QR Code; Qr.make_rmqr encodes rMQR
# (ISO/IEC 23941); Qr.make_structured splits text across a Structured Append
# sequence and returns an Array of Qr::Code.
#
# The native extension (lib/qr/qr_ruby) defines these functions and the
# Qr::Code, Qr::Decoded, Qr::Segment, Qr::StructuredAppend and Qr::Error
# classes.
module Qr
  autoload :VERSION, "qr/version"
end

# Platform gems carry one precompiled extension per Ruby ABI under
# lib/qr/<major>.<minor>/; a source checkout has it at lib/qr/qr_ruby.
ruby_abi = RUBY_VERSION.split(".").take(2).join(".")
begin
  require "qr/#{ruby_abi}/qr_ruby"
rescue LoadError
  require "qr/qr_ruby"
end
