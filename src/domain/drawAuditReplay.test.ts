import { describe, expect, it } from "vitest";
import { summarizeDrawAuditReplay } from "./drawAuditReplay";

const names = new Map([
  ["participant_a", "Astra"],
  ["participant_b", "Boreal"],
  ["participant_c", "Cypher"]
]);

describe("draw audit replay", () => {
  it("summarizes persisted draw audit details with participant names", () => {
    const summary = summarizeDrawAuditReplay(
      {
        seed: "poolaupot-official-123",
        algorithm: "poolaupot.weighted-without-replacement.v1",
        engineVersion: "0.1.0",
        generatedAt: "2026-08-15T03:00:00.000Z",
        selectedParticipantIds: ["participant_b"],
        candidates: [
          {
            participantId: "participant_a",
            eligible: true,
            exclusions: [],
            weight: 120,
            weightBreakdown: [{ label: "Base", value: 100 }]
          },
          {
            participantId: "participant_b",
            eligible: true,
            exclusions: [],
            weight: 80,
            weightBreakdown: [{ label: "Base", value: 80 }]
          },
          {
            participantId: "participant_c",
            eligible: false,
            exclusions: [{ code: "cooldown", message: "Cooldown actif" }],
            weight: 0,
            weightBreakdown: [{ label: "Base", value: 100 }]
          }
        ]
      },
      names
    );

    expect(summary?.selectedNames).toEqual(["Boreal"]);
    expect(summary?.candidateCount).toBe(3);
    expect(summary?.eligibleCount).toBe(2);
    expect(summary?.excludedCount).toBe(1);
    expect(summary?.totalEligibleWeight).toBe(200);
    expect(summary?.candidates[0].participantId).toBe("participant_b");
    expect(summary?.candidates[2].exclusions[0].message).toBe("Cooldown actif");
  });

  it("summarizes structured draw blocks from persisted audits", () => {
    const summary = summarizeDrawAuditReplay(
      {
        seed: "poolaupot-structured",
        algorithm: "poolaupot.structured-weighted-without-replacement.v1",
        engineVersion: "0.1.0",
        generatedAt: "2026-08-15T03:00:00.000Z",
        selectedParticipantIds: ["participant_a", "participant_b"],
        structuredPlan: {
          id: "main-plus-backup",
          label: "Principal + remplaçant",
          totalSelectedCount: 2,
          blocks: [
            {
              id: "main",
              label: "Table principale",
              selectedCount: 1,
              selectedParticipantIds: ["participant_a"]
            },
            {
              id: "backup",
              label: "Remplaçant",
              selectedCount: 1,
              selectedParticipantIds: ["participant_b"]
            }
          ]
        },
        candidates: [
          {
            participantId: "participant_a",
            eligible: true,
            exclusions: [],
            weight: 120,
            weightBreakdown: [{ label: "Base", value: 100 }]
          },
          {
            participantId: "participant_b",
            eligible: true,
            exclusions: [],
            weight: 80,
            weightBreakdown: [{ label: "Base", value: 80 }]
          }
        ]
      },
      names
    );

    expect(summary?.structuredPlan?.label).toBe("Principal + remplaçant");
    expect(summary?.structuredPlan?.blocks[0].selectedNames).toEqual(["Astra"]);
    expect(summary?.structuredPlan?.blocks[1].selectedNames).toEqual(["Boreal"]);
  });

  it("rejects malformed audit payloads", () => {
    expect(summarizeDrawAuditReplay({ seed: "missing fields" }, names)).toBeNull();
    expect(summarizeDrawAuditReplay(null, names)).toBeNull();
  });
});
