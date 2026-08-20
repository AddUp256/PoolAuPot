import type { RandomSource } from "./random";

// Requested after launch: a Yu-Gi-Oh-style tournament format where exactly
// one duel is ever in progress -- draw a rule, draw 2 players from the
// chat !join queue, play, confirm a winner or abandon (never affecting
// scores), with a rule already pre-drawn for the *next* duel while the
// current one is still being played. See docs/ux-corrective-roadmap.md.

export interface DuelRule {
  id: string;
  name: string;
  description: string | null;
}

export type DuelPhase = "rule" | "players" | "duel";

export interface DuelWorkflowState {
  /** The rule the current (or about-to-start) duel is played under. Null means no rule has been picked yet -- phase "rule". */
  currentRuleId: string | null;
  /** Pre-drawn while a duel is in progress, for whichever duel comes next once a real winner is recorded. Not consumed by an abandon. */
  nextRuleId: string | null;
  playerAId: string | null;
  playerBId: string | null;
}

export const initialDuelWorkflowState: DuelWorkflowState = {
  currentRuleId: null,
  nextRuleId: null,
  playerAId: null,
  playerBId: null
};

export function deriveDuelPhase(state: DuelWorkflowState): DuelPhase {
  if (!state.currentRuleId) {
    return "rule";
  }

  if (!state.playerAId || !state.playerBId) {
    return "players";
  }

  return "duel";
}

export function confirmDuelRule(state: DuelWorkflowState, ruleId: string): DuelWorkflowState {
  return { ...state, currentRuleId: ruleId };
}

export function confirmDuelPlayers(
  state: DuelWorkflowState,
  playerAId: string,
  playerBId: string
): DuelWorkflowState {
  return { ...state, playerAId, playerBId };
}

export function setNextDuelRule(state: DuelWorkflowState, ruleId: string): DuelWorkflowState {
  return { ...state, nextRuleId: ruleId };
}

/**
 * A real winner was recorded. The rule pre-drawn for "the next duel" (if
 * any) becomes the current rule; if none was pre-drawn, currentRuleId
 * goes back to null and the workflow returns to the rule-draw phase.
 */
export function completeDuelWithWinner(state: DuelWorkflowState): DuelWorkflowState {
  return {
    currentRuleId: state.nextRuleId,
    nextRuleId: null,
    playerAId: null,
    playerBId: null
  };
}

/**
 * "Duel abandonné" -- never touches scores. The rule stays exactly what
 * it was for the redo (NOT the pre-drawn next-duel rule), unless the
 * organizer explicitly re-spins the next-duel wheel themselves
 * (setNextDuelRule can be called at any time regardless of phase, so
 * that "explicit re-spin" path needs no special-casing here).
 */
export function abandonDuel(state: DuelWorkflowState): DuelWorkflowState {
  return {
    ...state,
    playerAId: null,
    playerBId: null
  };
}

export function pickRandomRule(rules: DuelRule[], random: RandomSource): DuelRule | null {
  if (rules.length === 0) {
    return null;
  }

  const index = Math.min(rules.length - 1, Math.floor(random.next() * rules.length));
  return rules[index];
}
