# frozen_string_literal: true

# Qr — Ruby bindings for the `qr-core` QR Code (ISO/IEC 18004) encoder.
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
# The native extension (lib/qr/qr_ruby) defines Qr.make, Qr.make_micro,
# Qr::Code and Qr::Error.
module Qr
  autoload :VERSION, "qr/version"
end

require "qr/qr_ruby"
