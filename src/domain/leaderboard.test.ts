import { describe, expect, it } from "vitest";
import { createParticipant } from "./participants";
import { computeLeaderboard, normalizeTieBreakers } from "./leaderboard";

describe("leaderboard", () => {
  it("orders rows by points, wins and winrate", () => {
    const [a, b, c] = ["Astra", "Boreal", "Cypher"].map((displayName) =>
      createParticipant({ displayName, now: "2026-08-15T00:00:00.000Z" })
    );

    const rows = computeLeaderboard([a, b, c], [
      { id: "match_1", participantAId: a.id, participantBId: b.id, winnerId: a.id },
      { id: "match_2", participantAId: b.id, participantBId: c.id, winnerId: null },
      { id: "match_3", participantAId: c.id, participantBId: a.id, winnerId: c.id }
    ]);

    expect(rows[0].displayName).toBe("Cypher");
    expect(rows[0].points).toBe(4);
    expect(rows[2].displayName).toBe("Boreal");
  });

  it("applies the forfeit penalty to the losing participant", () => {
    const [a, b] = ["Astra", "Boreal"].map((displayName) =>
      createParticipant({ displayName, now: "2026-08-15T00:00:00.000Z" })
    );

    const rows = computeLeaderboard([a, b], [
      { id: "match_1", participantAId: a.id, participantBId: b.id, winnerId: a.id, isForfeit: true }
    ]);

    expect(rows[0].displayName).toBe("Astra");
    expect(rows[0].points).toBe(3);
    expect(rows[1].displayName).toBe("Boreal");
    expect(rows[1].points).toBe(-1);
  });

  it("applies a suspension penalty on top of match results, not instead of them", () => {
    const [a, b] = ["Astra", "Boreal"].map((displayName) =>
      createParticipant({ displayName, now: "2026-08-15T00:00:00.000Z" })
    );

    const rows = computeLeaderboard(
      [a, b],
      [{ id: "match_1", participantAId: a.id, participantBId: b.id, winnerId: a.id }],
      undefined,
      { [a.id]: -1 }
    );

    const astra = rows.find((row) => row.displayName === "Astra");
    const boreal = rows.find((row) => row.displayName === "Boreal");

    // 3 for the win, minus the 1-point penalty.
    expect(astra?.points).toBe(2);
    expect(astra?.wins).toBe(1);
    expect(boreal?.points).toBe(0);
  });

  it("can change the tie-breaker order", () => {
    const [a, b, c] = ["Astra", "Boreal", "Cypher"].map((displayName) =>
      createParticipant({ displayName, now: "2026-08-15T00:00:00.000Z" })
    );

    const rows = computeLeaderboard(
      [a, b, c],
      [
        { id: "match_1", participantAId: a.id, participantBId: c.id, winnerId: a.id },
        { id: "match_3", participantAId: c.id, participantBId: a.id, winnerId: c.id }
      ],
      {
        winPoints: 3,
        drawPoints: 1,
        lossPoints: 0,
        forfeitPenalty: -1,
        tieBreakers: ["losses", "points", "name"]
      }
    );

    expect(rows[0].displayName).toBe("Boreal");
  });

  it("deduplicates tie-breakers and appends stable fallbacks", () => {
    expect(normalizeTieBreakers(["wins", "wins"])).toEqual([
      "wins",
      "points",
      "winRate",
      "played",
      "name"
    ]);
  });
});
