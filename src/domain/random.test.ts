import { describe, expect, it } from "vitest";
import { createEntropySeed, createSeededRandom } from "./random";

describe("createEntropySeed", () => {
  it("includes the given prefix", () => {
    expect(createEntropySeed("poolaupot-official")).toMatch(/^poolaupot-official-/);
  });

  it("produces unique seeds across calls", () => {
    const seeds = new Set(Array.from({ length: 50 }, () => createEntropySeed("draw")));
    expect(seeds.size).toBe(50);
  });

  it("feeds a working seeded random source", () => {
    const seed = createEntropySeed("dice");
    const first = createSeededRandom(seed).next();
    const second = createSeededRandom(seed).next();

    expect(first).toBe(second);
    expect(first).toBeGreaterThanOrEqual(0);
    expect(first).toBeLessThan(1);
  });
});
