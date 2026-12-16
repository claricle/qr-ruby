# frozen_string_literal: true

require "bundler/gem_tasks"

GEMSPEC = Gem::Specification.load(File.expand_path("claricle-qr.gemspec", __dir__))

Dir.glob(File.expand_path("rakelib/*.rake", __dir__)).each { |r| load r }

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
