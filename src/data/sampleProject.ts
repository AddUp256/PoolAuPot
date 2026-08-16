import { createSeededRandom } from "../domain/random";
import { rollDiceExpression } from "../domain/dice";
import {
  createParticipant,
  type Participant,
  type PlatformKind
} from "../domain/participants";
import type { DrawConfig, ParticipationHistoryEntry } from "../domain/drawEngine";
import type { MatchResult } from "../domain/leaderboard";
import { createDomainEvent, type DomainEvent } from "../domain/events";

const now = "2026-08-15T01:00:00.000Z";

const participantSeeds: Array<[string, PlatformKind, string]> = [
  ["DragonYGO", "twitch", "tw_dragon"],
  ["Mistral", "youtube", "yt_mistral"],
  ["Nova", "twitch", "tw_nova"],
  ["Rook", "manual", "manual_rook"],
  ["Iris", "csv", "csv_iris"],
  ["Vega", "twitch", "tw_vega"],
  ["Orion", "youtube", "yt_orion"],
  ["Lumen", "manual", "manual_lumen"]
];

export function buildSampleProject() {
  const participants = participantSeeds.map(([displayName, platform, stablePlatformId]) =>
    createParticipant(
      {
        displayName,
        identity: {
          platform,
          stablePlatformId,
          displayName
        },
        now
      },
      { caseSensitive: false, ignoredSeparators: [" ", "_", "-"], trimWhitespace: true, unicode: "NFKC" }
    )
  );

  participants[5] = { ...participants[5], status: "banned" };

  const queueParticipantIds = participants
    .filter((participant) => participant.status === "active")
    .slice(0, 6)
    .map((participant) => participant.id);

  const history: ParticipationHistoryEntry[] = [
    { participantId: participants[0].id, roundId: "round_001", roundIndex: 1 },
    { participantId: participants[3].id, roundId: "round_001", roundIndex: 1 },
    { participantId: participants[1].id, roundId: "round_002", roundIndex: 2 },
    { participantId: participants[4].id, roundId: "round_002", roundIndex: 2 }
  ];

  const drawConfig: DrawConfig = {
    selectedCount: 2,
    requireJoin: true,
    queueParticipantIds,
    cooldownRounds: 1,
    preventImmediateRepeat: true,
    baseWeight: 100,
    neverSelectedBonus: 35,
    waitingRoundBonus: 20,
    maxWaitingBonus: 80
  };

  const matches: MatchResult[] = [
    {
      id: "match_001",
      participantAId: participants[0].id,
      participantBId: participants[3].id,
      winnerId: participants[0].id
    },
    {
      id: "match_002",
      participantAId: participants[1].id,
      participantBId: participants[4].id,
      winnerId: null
    },
    {
      id: "match_003",
      participantAId: participants[2].id,
      participantBId: participants[6].id,
      winnerId: participants[6].id
    }
  ];

  const diceAudit = rollDiceExpression("1d6+2", createSeededRandom("poolaupot-sample-dice"), now);

  const events: DomainEvent[] = [
    createDomainEvent({
      type: "project.created",
      projectId: "project_poolaupot",
      actorId: "user_creator",
      installationId: "install_local",
      occurredAt: "2026-08-15T00:55:00.000Z",
      payload: { name: "PoolAuPot" }
    }),
    createDomainEvent({
      type: "participation.opened",
      projectId: "project_poolaupot",
      seasonId: "season_ygo_2026",
      actorId: "user_creator",
      installationId: "install_local",
      occurredAt: "2026-08-15T01:00:00.000Z",
      payload: { queueSize: queueParticipantIds.length }
    }),
    createDomainEvent({
      type: "dice.rolled",
      projectId: "project_poolaupot",
      seasonId: "season_ygo_2026",
      actorId: "user_creator",
      installationId: "install_local",
      occurredAt: diceAudit.rolledAt,
      payload: diceAudit
    })
  ];

  return {
    projectName: "PoolAuPot",
    seasonName: "Championnat ouvert Yu-Gi-Oh! 2026",
    participants: participants as Participant[],
    drawConfig,
    history,
    matches,
    events
  };
}
