# frozen_string_literal: true

require "rb_sys/extensiontask"

gemspec = defined?(GEMSPEC) ? GEMSPEC : Gem::Specification.load(
  File.expand_path("../eikomatrix-qr.gemspec", __dir__)
)

RbSys::ExtensionTask.new("qr_ruby", gemspec) do |ext|
  ext.lib_dir = "lib/eikomatrix/qr"
end
