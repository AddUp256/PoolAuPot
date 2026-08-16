import { describe, expect, it } from "vitest";
import { parseDiceExpression, rollDiceExpression } from "./dice";
import { createSeededRandom } from "./random";
import type { RandomSource } from "./random";

function scriptedRandom(values: number[]): RandomSource {
  let index = 0;

  return {
    seed: "scripted",
    next() {
      const value = values[index] ?? 0;
      index += 1;
      return value;
    }
  };
}

function dieRolls(...rolls: number[]): number[] {
  return rolls.map((roll) => (roll - 1) / 6);
}

describe("dice", () => {
  it("parses combined dice expressions", () => {
    expect(parseDiceExpression("2d6+1d12-3")).toEqual([
      { sign: 1, count: 2, faces: 6 },
      { sign: 1, count: 1, faces: 12 },
      { sign: -1, value: 3 }
    ]);
  });

  it("parses keep, drop, exploding and success modifiers", () => {
    expect(parseDiceExpression("4d6kh3+2d8dl1+1d6!+5d10>=8")).toEqual([
      {
        sign: 1,
        count: 4,
        faces: 6,
        modifiers: [{ kind: "selection", mode: "keepHighest", count: 3 }]
      },
      {
        sign: 1,
        count: 2,
        faces: 8,
        modifiers: [{ kind: "selection", mode: "dropLowest", count: 1 }]
      },
      {
        sign: 1,
        count: 1,
        faces: 6,
        modifiers: [{ kind: "explode" }]
      },
      {
        sign: 1,
        count: 5,
        faces: 10,
        modifiers: [{ kind: "success", comparison: ">=", target: 8 }]
      }
    ]);
  });

  it("rolls deterministically with an audit trail", () => {
    const first = rollDiceExpression("2d6+1", createSeededRandom("dice-seed"));
    const second = rollDiceExpression("2d6+1", createSeededRandom("dice-seed"));

    expect(first.total).toBe(second.total);
    expect(first.terms[0]).toMatchObject({ kind: "dice", count: 2, faces: 6 });
  });

  it("keeps the highest dice in deterministic roll order", () => {
    const audit = rollDiceExpression("4d6kh3", scriptedRandom(dieRolls(1, 6, 3, 5)));
    const term = audit.terms[0];

    expect(audit.total).toBe(14);
    expect(term).toMatchObject({
      kind: "dice",
      rolls: [1, 6, 3, 5],
      keptRolls: [6, 3, 5],
      droppedRolls: [1],
      subtotal: 14
    });
  });

  it("explodes max rolls until a non-max roll appears", () => {
    const audit = rollDiceExpression("1d6!", scriptedRandom(dieRolls(6, 6, 2)));

    expect(audit.total).toBe(14);
    expect(audit.terms[0]).toMatchObject({
      kind: "dice",
      rolls: [6, 6, 2],
      keptRolls: [6, 6, 2]
    });
  });

  it("counts successes after dice are kept", () => {
    const audit = rollDiceExpression("5d6>=5", scriptedRandom(dieRolls(1, 5, 6, 4, 5)));
    const term = audit.terms[0];

    expect(audit.total).toBe(3);
    expect(term).toMatchObject({
      kind: "dice",
      successCount: 3,
      subtotal: 3
    });
  });

  it("rejects invalid expressions", () => {
    expect(() => parseDiceExpression("2d1")).toThrow("faces");
    expect(() => parseDiceExpression("2d6kh3")).toThrow("gardés");
    expect(() => parseDiceExpression("4d6dl4")).toThrow("jetés");
    expect(() => parseDiceExpression("4d6>=7")).toThrow("seuil");
  });
});
