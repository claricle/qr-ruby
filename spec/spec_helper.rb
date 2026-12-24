# frozen_string_literal: true

require "eikomatrix/qr"

require_relative "support/ractor"

SPEC_FIXTURES = File.expand_path("fixtures", __dir__)

RSpec.configure do |config|
  config.expect_with :rspec do |expectations|
    expectations.include_chain_clauses_in_custom_matcher_descriptions = true
  end

  config.mock_with :rspec do |mocks|
    mocks.verify_partial_doubles = true
  end

  config.shared_context_metadata_behavior = :apply_to_host_groups
  config.order = :random
  Kernel.srand config.seed
end

# Width and height of an 8-bit RGBA PNG, read from its IHDR chunk.
def png_dimensions(png)
  png.byteslice(16, 8).unpack("NN")
end

def fixture_text(name)
  File.read(File.join(SPEC_FIXTURES, name))
end

def fixture_bytes(name)
  File.binread(File.join(SPEC_FIXTURES, name))
end
