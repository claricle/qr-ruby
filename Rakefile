# frozen_string_literal: true

require "bundler/gem_tasks"
require "rubygems/package_task"

GEMSPEC = Gem::Specification.load(File.expand_path("eikomatrix-qr.gemspec", __dir__))

Dir.glob(File.expand_path("rakelib/*.rake", __dir__)).each { |r| load r }

# ===== Native Gem Building =====
# The platform-gem cross builds run through rb-sys-dock (the
# oxidize-rb/actions/cross-gem action in .github/workflows): inside the
# dock container RUBY_TARGET is set, which flips the rb-sys ExtensionTask
# into cross mode and defines the native qr_ruby packaging tasks.
# rake-compiler stages the prebuilt qr_ruby cdylib into lib/eikomatrix/qr/, clears
# spec.extensions (no compile on install) and rb-sys strips the rb_sys
# dependency and the Rust sources from each platform gem. Locally,
# `rake gem:native:any` keeps building the plain ruby-platform SOURCE gem
# (compile on install).
namespace :gem do
  desc "Build source gem (compile on install)"
  task "native:any" do
    sh "rake gem:platform:any gem"
  end

  desc "Define the gem task to build on any platform (compile on install)"
  task "platform:any" do
    spec = Gem::Specification.load("eikomatrix-qr.gemspec").dup
    task = Gem::PackageTask.new(spec)
    task.define
  end
end

begin
  require "rspec/core/rake_task"

  desc "Run the spec suite"
  RSpec::Core::RakeTask.new(:spec)

  task default: :spec
rescue LoadError
  # RSpec is a development dependency; `rake compile` works without it.
  desc "Run the spec suite (requires rspec)"
  task :spec do
    abort "RSpec is not installed; run `bundle install` first."
  end
  task default: :spec
end
