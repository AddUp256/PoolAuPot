import { describe, expect, it } from "vitest";
import {
  abandonDuel,
  completeDuelWithWinner,
  confirmDuelPlayers,
  confirmDuelRule,
  deriveDuelPhase,
  initialDuelWorkflowState,
  pickRandomRule,
  setNextDuelRule,
  type DuelRule
} from "./duelWorkflow";
import { createSeededRandom } from "./random";

describe("duel workflow phases", () => {
  it("starts at the rule-draw phase", () => {
    expect(deriveDuelPhase(initialDuelWorkflowState)).toBe("rule");
  });

  it("moves to the player-draw phase once a rule is confirmed", () => {
    const state = confirmDuelRule(initialDuelWorkflowState, "rule_1");
    expect(deriveDuelPhase(state)).toBe("players");
  });

  it("moves to the duel-in-progress phase once both players are confirmed", () => {
    const state = confirmDuelPlayers(
      confirmDuelRule(initialDuelWorkflowState, "rule_1"),
      "participant_a",
      "participant_b"
    );
    expect(deriveDuelPhase(state)).toBe("duel");
  });
});

describe("completing a duel with a real winner", () => {
  it("falls back to the rule-draw phase when no rule was pre-drawn for the next duel", () => {
    const inDuel = confirmDuelPlayers(
      confirmDuelRule(initialDuelWorkflowState, "rule_1"),
      "participant_a",
      "participant_b"
    );

    const next = completeDuelWithWinner(inDuel);

    expect(next.currentRuleId).toBeNull();
    expect(next.playerAId).toBeNull();
    expect(next.playerBId).toBeNull();
    expect(deriveDuelPhase(next)).toBe("rule");
  });

  it("promotes the pre-drawn next-duel rule to the current rule and returns to the player-draw phase", () => {
    const inDuel = setNextDuelRule(
      confirmDuelPlayers(confirmDuelRule(initialDuelWorkflowState, "rule_1"), "participant_a", "participant_b"),
      "rule_2"
    );

    const next = completeDuelWithWinner(inDuel);

    expect(next.currentRuleId).toBe("rule_2");
    expect(next.nextRuleId).toBeNull();
    expect(deriveDuelPhase(next)).toBe("players");
  });
});

describe("abandoning a duel", () => {
  it("keeps the same rule for the redo instead of consuming the pre-drawn next-duel rule", () => {
    const inDuel = setNextDuelRule(
      confirmDuelPlayers(confirmDuelRule(initialDuelWorkflowState, "rule_1"), "participant_a", "participant_b"),
      "rule_2"
    );

    const next = abandonDuel(inDuel);

    expect(next.currentRuleId).toBe("rule_1");
    expect(next.nextRuleId).toBe("rule_2");
    expect(next.playerAId).toBeNull();
    expect(next.playerBId).toBeNull();
    expect(deriveDuelPhase(next)).toBe("players");
  });

  it("lets the organizer explicitly re-spin the next-duel wheel after an abandon, overriding the earlier pre-draw", () => {
    const afterAbandon = abandonDuel(
      setNextDuelRule(
        confirmDuelPlayers(confirmDuelRule(initialDuelWorkflowState, "rule_1"), "participant_a", "participant_b"),
        "rule_2"
      )
    );

    const respun = setNextDuelRule(afterAbandon, "rule_3");

    expect(respun.currentRuleId).toBe("rule_1");
    expect(respun.nextRuleId).toBe("rule_3");
  });
});

describe("pickRandomRule", () => {
  const rules: DuelRule[] = [
    { id: "rule_1", name: "Best of 1", description: null },
    { id: "rule_2", name: "Best of 3", description: null },
    { id: "rule_3", name: "Draft restreint", description: null }
  ];

  it("returns null for an empty catalog", () => {
    expect(pickRandomRule([], createSeededRandom("seed"))).toBeNull();
  });

  it("always returns a rule from the catalog", () => {
    for (let attempt = 0; attempt < 20; attempt += 1) {
      const random = createSeededRandom(`seed-${attempt}`);
      const picked = pickRandomRule(rules, random);
      expect(picked).not.toBeNull();
      expect(rules.map((rule) => rule.id)).toContain(picked?.id);
    }
  });

  it("is deterministic for a fixed seed", () => {
    const first = pickRandomRule(rules, createSeededRandom("fixed-seed"));
    const second = pickRandomRule(rules, createSeededRandom("fixed-seed"));
    expect(first?.id).toBe(second?.id);
  });
});
