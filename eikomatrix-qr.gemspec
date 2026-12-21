# frozen_string_literal: true

Gem::Specification.new do |spec|
  spec.name = "eikomatrix-qr"
  spec.version = File.read(File.expand_path("lib/eikomatrix/qr/version.rb", __dir__))
                    .slice(/VERSION\s*=\s*"([^"]+)"/, 1)
  spec.platform = Gem::Platform::RUBY

  spec.authors = ["Ribose Inc."]
  spec.email = ["open.source@ribose.com"]

  spec.summary = "QR Code (ISO/IEC 18004, ISO/IEC 23941) encoder and decoder with SVG and PNG output, in Ruby."
  spec.description = "Ruby bindings for the eikomatrix-qr Rust crate: encode and decode QR Code, " \
                     "Micro QR Code and rMQR symbols, use FNC1 and Structured Append, inspect " \
                     "their module matrices, and render them to SVG and PNG."
  spec.homepage = "https://github.com/eikomatrix/eikomatrix-qr-ruby"
  spec.license = "BSD-2-Clause"

  spec.metadata = {
    "bug_tracker_uri" => "https://github.com/eikomatrix/eikomatrix-qr-ruby/issues",
    "changelog_uri" => "https://github.com/eikomatrix/eikomatrix-qr-ruby/blob/main/HISTORY.txt",
    "homepage_uri" => "https://github.com/eikomatrix/eikomatrix-qr-ruby",
    "source_code_uri" => "https://github.com/eikomatrix/eikomatrix-qr-ruby",
    "rubygems_mfa_required" => "true",
  }

  # Rust extension (Magnus)
  spec.extensions = ["ext/qr_ruby/extconf.rb"]

  spec.files = Dir.glob("{lib,ext,sig}/**/*") + %w[
    HISTORY.txt
    LICENSE
    Rakefile
    README.adoc
    Cargo.toml
    Cargo.lock
    eikomatrix-qr.gemspec
  ]
  spec.files.reject! { |f| File.directory?(f) }
  # Cargo build trees are never gem content.
  spec.files.reject! { |f| f.include?("/target/") || f.start_with?("target/") }
  spec.files.reject! { |f| f.include?("/.rb-sys/") || f.start_with?(".rb-sys/") }
  # Binaries are never tracked in git; a plain `gem build` compiles the
  # extension from the Rust sources.
  spec.files.reject! { |f| f =~ /\.(dll|so|dylib|lib|bundle)\Z/ }
  spec.files.reject! { |f| f =~ %r{\Aext/qr_ruby/(Makefile|mkmf\.log)\z} }
  spec.require_paths = ["lib"]

  spec.required_ruby_version = ">= 3.2.0"

  # Required to build the Rust extension
  spec.add_dependency "rb_sys", "~> 0.9.39"
end
