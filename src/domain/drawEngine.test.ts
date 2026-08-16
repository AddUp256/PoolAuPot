import { describe, expect, it } from "vitest";
import { createParticipant } from "./participants";
import {
  previewDraw,
  runStructuredWeightedDraw,
  runWeightedDraw,
  type DrawConfig,
  type StructuredDrawPlan
} from "./drawEngine";
import { createSeededRandom } from "./random";

function buildFixture() {
  const participants = ["Astra", "Boreal", "Cypher"].map((displayName) =>
    createParticipant({ displayName, now: "2026-08-15T00:00:00.000Z" })
  );

  const config: DrawConfig = {
    selectedCount: 1,
    requireJoin: true,
    queueParticipantIds: participants.map((participant) => participant.id),
    cooldownRounds: 1,
    preventImmediateRepeat: true,
    baseWeight: 100,
    neverSelectedBonus: 50,
    waitingRoundBonus: 20,
    maxWaitingBonus: 80
  };

  return { participants, config };
}

describe("draw engine", () => {
  it("excludes the latest selected participant when immediate repeat is blocked", () => {
    const { participants, config } = buildFixture();
    const preview = previewDraw(participants, config, [
      { participantId: participants[0].id, roundId: "round_1", roundIndex: 1 }
    ]);

    expect(preview.candidates[0].eligible).toBe(false);
    expect(preview.candidates[0].exclusions.map((reason) => reason.code)).toContain(
      "immediate_repeat"
    );
    expect(preview.eligibleCount).toBe(2);
  });

  it("produces deterministic weighted selections for a seed", () => {
    const { participants, config } = buildFixture();
    const preview = previewDraw(participants, config);

    const first = runWeightedDraw(preview, config, createSeededRandom("same-seed"));
    const second = runWeightedDraw(preview, config, createSeededRandom("same-seed"));

    expect(first.status).toBe("completed");
    expect(first.selectedParticipantIds).toEqual(second.selectedParticipantIds);
  });

  it("blocks when constraints leave too few candidates", () => {
    const { participants, config } = buildFixture();
    const preview = previewDraw(participants, { ...config, selectedCount: 4 });
    const run = runWeightedDraw(preview, { ...config, selectedCount: 4 }, createSeededRandom("x"));

    expect(run.status).toBe("blocked");
    expect(run.blockedReason).toContain("Tirage impossible");
  });

  it("assigns unique selections across structured draw blocks", () => {
    const { participants, config } = buildFixture();
    const preview = previewDraw(participants, config);
    const plan: StructuredDrawPlan = {
      id: "main-plus-backup",
      label: "Principal + remplaçant",
      blocks: [
        { id: "main", label: "Table principale", selectedCount: 1 },
        { id: "backup", label: "Remplaçant", selectedCount: 1 }
      ]
    };
    const run = runStructuredWeightedDraw(preview, plan, createSeededRandom("structured-seed"));

    expect(run.status).toBe("completed");
    expect(new Set(run.selectedParticipantIds).size).toBe(2);
    expect(run.audit.algorithm).toBe("poolaupot.structured-weighted-without-replacement.v1");
    expect(run.audit.structuredPlan?.blocks.map((block) => block.label)).toEqual([
      "Table principale",
      "Remplaçant"
    ]);
    expect(run.audit.structuredPlan?.blocks.flatMap((block) => block.selectedParticipantIds)).toEqual(
      run.selectedParticipantIds
    );
  });

  it("blocks structured plans that request more slots than eligible candidates", () => {
    const { participants, config } = buildFixture();
    const preview = previewDraw(participants, config);
    const plan: StructuredDrawPlan = {
      id: "too-large",
      label: "Trop grand",
      blocks: [
        { id: "main", label: "Table principale", selectedCount: 2 },
        { id: "backup", label: "Remplaçants", selectedCount: 2 }
      ]
    };
    const run = runStructuredWeightedDraw(preview, plan, createSeededRandom("blocked"));

    expect(run.status).toBe("blocked");
    expect(run.blockedReason).toContain("Tirage structuré impossible");
    expect(run.audit.structuredPlan?.totalSelectedCount).toBe(4);
  });
});
