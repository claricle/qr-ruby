# frozen_string_literal: true

require "spec_helper"

describe Eikomatrix::Qr::Code do
  subject(:code) { Eikomatrix::Qr.make("HELLO WORLD", error: "M", mask: 0) }

  describe "#matrix" do
    it "is a square array of rows of booleans" do
      matrix = code.matrix

      expect(matrix).to be_an(Array)
      expect(matrix.size).to eq(21)
      expect(matrix).to all(be_an(Array))
      expect(matrix.map(&:size)).to all(eq(21))
      expect(matrix.flatten).to all(be(true).or(be(false)))
    end

    it "matches to_ascii (# dark, . light)" do
      expected = code.to_ascii.lines.map do |line|
        line.chomp.chars.map { |c| c == "#" }
      end

      expect(code.matrix).to eq(expected)
    end

    it "is a fresh copy that does not mutate the code" do
      matrix = code.matrix
      matrix[0][0] = !matrix[0][0]

      expect(code.matrix[0][0]).not_to eq(matrix[0][0])
    end

    it "marks the finder pattern corners dark and the separator light" do
      expect(code.matrix[0][0]).to be(true)
      expect(code.matrix[0][6]).to be(true)
      expect(code.matrix[6][0]).to be(true)
      expect(code.matrix[7][7]).to be(false)
    end
  end

  describe "#module" do
    it "returns the module state at row, column" do
      expect(code.module(0, 0)).to be(true)
      expect(code.module(0, 7)).to be(false)
    end

    it "returns nil when out of bounds" do
      expect(code.module(21, 0)).to be_nil
      expect(code.module(0, 21)).to be_nil
      expect(code.module(-1, 0)).to be_nil
      expect(code.module(100_000, 0)).to be_nil
    end
  end

  describe "#dark?" do
    it "answers whether a module is dark, treating out-of-bounds as light" do
      expect(code.dark?(0, 0)).to be(true)
      expect(code.dark?(0, 7)).to be(false)
      expect(code.dark?(21, 21)).to be(false)
      expect(code.dark?(-1, 0)).to be(false)
    end
  end

  describe "#modules" do
    it "returns the row-major flat module grid" do
      expect(code.modules).to eq(code.matrix.flatten)
      expect(code.modules.size).to eq(21 * 21)
    end
  end

  describe "#to_ascii" do
    it "returns one line of #/. per row" do
      ascii = code.to_ascii

      expect(ascii.lines.size).to eq(21)
      expect(ascii.lines).to all(match(/\A[#.]{21}\n\z/))
    end
  end

  describe "metadata" do
    it "exposes version, width, height, mask, error_level, kind and quiet_zone" do
      expect(code.version).to eq(1)
      expect(code.width).to eq(21)
      expect(code.height).to eq(21)
      expect(code.mask).to eq(0)
      expect(code.error_level).to eq("M")
      expect(code.kind).to eq(:qr)
      expect(code.quiet_zone).to eq(4)
    end
  end
end
