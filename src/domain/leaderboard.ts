import type { EntityId } from "./ids";
import type { Participant } from "./participants";

export interface MatchResult {
  id: EntityId;
  participantAId: EntityId;
  participantBId: EntityId;
  winnerId: EntityId | null;
  isForfeit?: boolean;
}

export type LeaderboardTieBreaker =
  | "points"
  | "wins"
  | "winRate"
  | "played"
  | "draws"
  | "losses"
  | "name";

export interface LeaderboardRules {
  winPoints: number;
  drawPoints: number;
  lossPoints: number;
  forfeitPenalty: number;
  tieBreakers: LeaderboardTieBreaker[];
}

export interface LeaderboardRow {
  participantId: EntityId;
  displayName: string;
  played: number;
  wins: number;
  draws: number;
  losses: number;
  points: number;
  winRate: number;
}

export const defaultLeaderboardRules: LeaderboardRules = {
  winPoints: 3,
  drawPoints: 1,
  lossPoints: 0,
  forfeitPenalty: -1,
  tieBreakers: ["points", "wins", "winRate", "played", "name"]
};

const tieBreakerDirections: Record<LeaderboardTieBreaker, "asc" | "desc"> = {
  points: "desc",
  wins: "desc",
  winRate: "desc",
  played: "desc",
  draws: "desc",
  losses: "asc",
  name: "asc"
};

export function computeLeaderboard(
  participants: Participant[],
  matches: MatchResult[],
  rules: LeaderboardRules = defaultLeaderboardRules,
  penaltyPointsByParticipantId: Record<EntityId, number> = {}
): LeaderboardRow[] {
  const rows = new Map<EntityId, LeaderboardRow>();

  for (const participant of participants) {
    rows.set(participant.id, {
      participantId: participant.id,
      displayName: participant.displayName,
      played: 0,
      wins: 0,
      draws: 0,
      losses: 0,
      // Permanent deductions from a "suspendu avec pénalité" status
      // action (src-tauri suspend_participant) -- distinct from match
      // results, applied once up front so they flow through the same
      // tie-breaker sort as everything else.
      points: penaltyPointsByParticipantId[participant.id] ?? 0,
      winRate: 0
    });
  }

  for (const match of matches) {
    const a = rows.get(match.participantAId);
    const b = rows.get(match.participantBId);

    if (!a || !b) {
      continue;
    }

    a.played += 1;
    b.played += 1;

    if (match.winnerId === null) {
      a.draws += 1;
      b.draws += 1;
      a.points += rules.drawPoints;
      b.points += rules.drawPoints;
      continue;
    }

    const winner = rows.get(match.winnerId);
    const loser = match.winnerId === a.participantId ? b : a;

    if (!winner) {
      continue;
    }

    winner.wins += 1;
    loser.losses += 1;
    winner.points += rules.winPoints;
    loser.points += rules.lossPoints + (match.isForfeit ? rules.forfeitPenalty : 0);
  }

  return Array.from(rows.values())
    .map((row) => ({
      ...row,
      winRate: row.played === 0 ? 0 : row.wins / row.played
    }))
    .sort((a, b) => compareLeaderboardRows(a, b, rules.tieBreakers));
}

function compareLeaderboardRows(
  a: LeaderboardRow,
  b: LeaderboardRow,
  tieBreakers: LeaderboardTieBreaker[]
): number {
  for (const tieBreaker of normalizeTieBreakers(tieBreakers)) {
    const comparison = compareTieBreaker(a, b, tieBreaker);

    if (comparison !== 0) {
      return comparison;
    }
  }

  return 0;
}

export function normalizeTieBreakers(
  tieBreakers: LeaderboardTieBreaker[]
): LeaderboardTieBreaker[] {
  const normalized: LeaderboardTieBreaker[] = [];

  for (const tieBreaker of tieBreakers) {
    if (!normalized.includes(tieBreaker)) {
      normalized.push(tieBreaker);
    }
  }

  for (const fallback of defaultLeaderboardRules.tieBreakers) {
    if (!normalized.includes(fallback)) {
      normalized.push(fallback);
    }
  }

  if (!normalized.includes("name")) {
    normalized.push("name");
  }

  return normalized;
}

function compareTieBreaker(
  a: LeaderboardRow,
  b: LeaderboardRow,
  tieBreaker: LeaderboardTieBreaker
): number {
  if (tieBreaker === "name") {
    return a.displayName.localeCompare(b.displayName, "fr");
  }

  const key = tieBreaker === "points" ? "points" : tieBreaker;
  const left = a[key];
  const right = b[key];

  if (left === right) {
    return 0;
  }

  return tieBreakerDirections[tieBreaker] === "asc" ? left - right : right - left;
}
