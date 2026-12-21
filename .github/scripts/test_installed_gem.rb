#!/usr/bin/env ruby
# frozen_string_literal: true

# Installed-gem smoke test: runs AFTER `gem install pkg/eikomatrix-qr-*.gem`
# (never from the source tree). Verifies the native extension loads and
# the encoder round-trips a simple QR symbol.

require "eikomatrix/qr"

code = Eikomatrix::Qr.make("HELLO WORLD", error: "M", mask: 0)
abort "FAIL: expected version 1, got #{code.version}" unless code.version == 1
abort "FAIL: expected width 21, got #{code.width}" unless code.width == 21
abort "FAIL: expected kind :qr, got #{code.kind.inspect}" unless code.kind == :qr
abort "FAIL: svg output" unless code.svg.start_with?("<svg")
abort "FAIL: png output" unless code.png.start_with?("\x89PNG".b)

puts "PASS: eikomatrix-qr #{Eikomatrix::Qr::VERSION} native extension loaded " \
     "(#{code.kind} v#{code.version}, #{code.width}x#{code.height})"
