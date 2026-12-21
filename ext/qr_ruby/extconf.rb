# frozen_string_literal: true

require "mkmf"
require "rb_sys/mkmf"

# RubyInstaller on Windows is built with MinGW, but Cargo defaults to the
# MSVC host target there; select the matching Rust GNU target instead.
rust_target = ENV["RUST_TARGET"] || ENV["CARGO_BUILD_TARGET"]
if RUBY_PLATFORM.include?("mingw") && rust_target.to_s.empty?
  rust_target = if RbConfig::CONFIG["host_cpu"].match?(/i[3-6]86/)
                  "i686-pc-windows-gnu"
                else
                  "x86_64-pc-windows-gnu"
                end
  ENV["RUST_TARGET"] = rust_target
  system("rustup", "target", "add", rust_target,
         out: File::NULL, err: File::NULL)
end

# The Rust extension targets the CRuby C API through rb_sys/magnus.
# Install the compiled bundle under lib/eikomatrix/qr/qr_ruby so
# `require "eikomatrix/qr/qr_ruby"`
# resolves it.
create_rust_makefile("eikomatrix/qr/qr_ruby") do |r|
  # Create debug builds in dev, release in production
  r.profile = ENV.fetch("RB_SYS_CARGO_PROFILE", :dev).to_sym

  # RubyInstaller supplies MinGW headers. Bindgen otherwise discovers the
  # runner's MSVC headers when building a source gem outside the native CI.
  # Persisted into the generated Makefile for the later Cargo subprocess.
  if RUBY_PLATFORM.include?("mingw") && ENV.key?("RI_DEVKIT") &&
      ENV.key?("MSYSTEM_PREFIX")
    sysroot = ENV.fetch("RI_DEVKIT").tr("\\", "/") + ENV.fetch("MSYSTEM_PREFIX")
    r.env["BINDGEN_EXTRA_CLANG_ARGS"] = ENV.fetch("BINDGEN_EXTRA_CLANG_ARGS") do
      "--target=#{rust_target} --sysroot=#{sysroot} " \
        "-D__AVX512VLFP16INTRIN_H -D__AVX512FP16INTRIN_H"
    end
  end

  # cargo rustc builds dependency cdylibs verbatim; on macOS every dylib in
  # the build resolves ruby symbols from the host process at load time, so
  # every link must tolerate undefined symbols. (extconf runs as a
  # subprocess, so this must be baked into the Makefile.)
  if RbConfig::CONFIG["host_os"].include?("darwin")
    r.extra_rustflags = %w[-C link-arg=-Wl,-undefined,dynamic_lookup]
  end

  # Enable stable API compiled fallback for ruby-head and older Ruby versions
  r.use_stable_api_compiled_fallback = true

  # Force install rust toolchain if needed (also RB_SYS_FORCE_INSTALL_RUST_TOOLCHAIN=true)
  r.force_install_rust_toolchain = false
end
