import { describe, expect, it } from "vitest";
import { parseChatCommand, type ChatMessage } from "./chatCommands";
import { computeLeaderboard, type MatchResult } from "./leaderboard";
import type { Participant } from "./participants";

function buildChatBurst(count: number): ChatMessage[] {
  const commands = ["!inscription", "!join", "!leave", "hello there", "!register"];

  return Array.from({ length: count }, (_, index) => ({
    id: `message_${index}`,
    platform: index % 2 === 0 ? "twitch" : "youtube",
    authorDisplayName: `Viewer${index}`,
    authorStableId: `stable_${index}`,
    text: `${commands[index % commands.length]} GameName${index}`,
    receivedAt: new Date(index).toISOString()
  }));
}

function buildLeaderboardFixture(participantCount: number, matchesPerParticipant: number) {
  const participants: Participant[] = Array.from({ length: participantCount }, (_, index) => ({
    id: `participant_${index}`,
    displayName: `Participant${index}`,
    normalizedGameName: `participant${index}`,
    status: "active",
    identities: [],
    createdAt: "2026-01-01T00:00:00.000Z",
    updatedAt: "2026-01-01T00:00:00.000Z"
  }));

  const matches: MatchResult[] = [];
  for (let index = 0; index < participantCount * matchesPerParticipant; index += 1) {
    const a = index % participantCount;
    const b = (index + 1) % participantCount;
    matches.push({
      id: `match_${index}`,
      participantAId: `participant_${a}`,
      participantBId: `participant_${b}`,
      winnerId: index % 3 === 0 ? `participant_${a}` : `participant_${b}`,
      isForfeit: index % 25 === 0
    });
  }

  return { participants, matches };
}

describe("chat burst load", () => {
  it("parses 20000 chat messages within a bounded time and preserves correctness", () => {
    const messages = buildChatBurst(20_000);

    const start = performance.now();
    const parsed = messages.map(parseChatCommand);
    const elapsedMs = performance.now() - start;

    expect(parsed).toHaveLength(20_000);
    expect(parsed[0].kind).toBe("register");
    expect(parsed[3].kind).toBe("unknown");
    expect(elapsedMs).toBeLessThan(2_000);
  });
});

describe("large leaderboard load", () => {
  it("computes a leaderboard for 2000 participants and 20000 matches within a bounded time", () => {
    const { participants, matches } = buildLeaderboardFixture(2_000, 10);

    const start = performance.now();
    const rows = computeLeaderboard(participants, matches);
    const elapsedMs = performance.now() - start;

    const totalPlayed = rows.reduce((sum, row) => sum + row.played, 0);

    expect(rows).toHaveLength(2_000);
    expect(totalPlayed).toBe(matches.length * 2);
    expect(elapsedMs).toBeLessThan(2_000);
  });
});
