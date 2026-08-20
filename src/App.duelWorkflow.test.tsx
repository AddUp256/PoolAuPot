import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DuelWorkflowPanel } from "./App";
import {
  banParticipant,
  createMatch,
  liftAllActiveSuspensions,
  listProjectDuelRules,
  listProjectParticipants,
  listProjectQueueEntries,
  recordMatchResult,
  updateParticipantStatus,
  type LocalParticipantSummary,
  type LocalQueueEntrySummary
} from "./infrastructure/localPersistence";

// Requested after launch: the Yu-Gi-Oh-style duel workflow -- draw a
// rule, draw exactly 2 players from among those who typed !join, play,
// then declare a winner (a real recorded match) or abandon (no score
// impact). See src/domain/duelWorkflow.ts and
// docs/ux-corrective-roadmap.md.

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
  invoke: vi.fn()
}));

vi.mock("./infrastructure/localPersistence", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./infrastructure/localPersistence")>();
  return {
    ...actual,
    isTauriRuntime: () => true,
    listProjectParticipants: vi.fn(),
    listProjectQueueEntries: vi.fn(),
    listProjectDuelRules: vi.fn(),
    createMatch: vi.fn(),
    liftAllActiveSuspensions: vi.fn(),
    recordMatchResult: vi.fn(),
    joinParticipantToQueue: vi.fn(),
    updateParticipantStatus: vi.fn(),
    suspendParticipant: vi.fn(),
    banParticipant: vi.fn()
  };
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

function participant(id: string, displayName: string): LocalParticipantSummary {
  return {
    id,
    projectId: "project_1",
    displayName,
    normalizedGameName: displayName.toLowerCase(),
    status: "active",
    createdAt: "2026-08-20T00:00:00.000Z",
    updatedAt: "2026-08-20T00:00:00.000Z",
    identityCount: 0,
    penaltyPoints: 0
  };
}

function queueEntry(participantId: string, displayName: string): LocalQueueEntrySummary {
  return {
    id: `queue_${participantId}`,
    queueId: "queue_1",
    projectId: "project_1",
    seasonId: "season_1",
    participantId,
    participantDisplayName: displayName,
    state: "active",
    joinedAt: "2026-08-20T00:00:00.000Z",
    leftAt: null,
    source: "chat"
  };
}

function setUpTwoJoinedPlayers() {
  vi.mocked(listProjectParticipants).mockResolvedValue([
    participant("participant_a", "Aline"),
    participant("participant_b", "Boris")
  ]);
  vi.mocked(listProjectQueueEntries).mockResolvedValue([
    queueEntry("participant_a", "Aline"),
    queueEntry("participant_b", "Boris")
  ]);
  vi.mocked(listProjectDuelRules).mockResolvedValue([
    {
      id: "duel_rule_1",
      projectId: "project_1",
      name: "Best of 1",
      description: null,
      createdAt: "2026-08-20T00:00:00.000Z",
      updatedAt: "2026-08-20T00:00:00.000Z"
    }
  ]);
}

describe("DuelWorkflowPanel", () => {
  it("shows an empty-project note when no project is active", async () => {
    render(<DuelWorkflowPanel projectId={null} />);
    await settle();

    expect(screen.getByText("Aucun projet actif.")).toBeInTheDocument();
  });

  it("runs rule -> players -> duel -> winner, then cycles back to a fresh rule draw", async () => {
    setUpTwoJoinedPlayers();
    vi.mocked(createMatch).mockResolvedValue({
      id: "match_1",
      projectId: "project_1",
      seasonId: "season_1",
      participantAId: "participant_a",
      participantADisplayName: "Aline",
      participantBId: "participant_b",
      participantBDisplayName: "Boris",
      winnerId: null,
      winnerDisplayName: null,
      resultType: "pending",
      status: "pending",
      createdAt: "2026-08-20T00:00:00.000Z",
      updatedAt: "2026-08-20T00:00:00.000Z"
    } as never);
    vi.mocked(liftAllActiveSuspensions).mockResolvedValue([]);
    vi.mocked(recordMatchResult).mockResolvedValue({
      status: "recorded",
      matchSummary: {} as never,
      previousWinnerId: null,
      previousStatus: "pending",
      previousResultType: "pending",
      previousForfeitParticipantId: null,
      undoOfEventId: null,
      eventId: "event_1"
    });

    render(<DuelWorkflowPanel projectId="project_1" />);
    await settle();

    fireEvent.click(screen.getByText("Tirer une règle au hasard"));
    expect(screen.getByText(/Règle tirée/)).toBeInTheDocument();

    fireEvent.click(screen.getByText("Tirer 2 joueurs parmi la file"));
    expect(screen.getByText("Aline")).toBeInTheDocument();
    expect(screen.getByText("Boris")).toBeInTheDocument();

    fireEvent.click(screen.getByText("Confirmer le duel"));
    await settle();

    const [calledProjectId, calledPlayerAId, calledPlayerBId] = vi.mocked(createMatch).mock
      .calls[0];
    expect(calledProjectId).toBe("project_1");
    expect([calledPlayerAId, calledPlayerBId].sort()).toEqual(["participant_a", "participant_b"]);
    expect(vi.mocked(liftAllActiveSuspensions)).toHaveBeenCalledWith("project_1");
    expect(screen.getByText(/Aline.*vs.*Boris|Boris.*vs.*Aline/)).toBeInTheDocument();

    fireEvent.click(screen.getByText("Victoire Aline"));
    await settle();

    expect(vi.mocked(recordMatchResult)).toHaveBeenCalledWith("project_1", "match_1", {
      resultType: "win",
      winnerId: "participant_a"
    });
    expect(screen.getByText("Tirer une règle au hasard")).toBeInTheDocument();
  });

  it("abandoning a duel keeps the same rule instead of returning to the rule-draw step", async () => {
    setUpTwoJoinedPlayers();
    vi.mocked(createMatch).mockResolvedValue({
      id: "match_1",
      projectId: "project_1",
      seasonId: "season_1",
      participantAId: "participant_a",
      participantADisplayName: "Aline",
      participantBId: "participant_b",
      participantBDisplayName: "Boris",
      winnerId: null,
      winnerDisplayName: null,
      resultType: "pending",
      status: "pending",
      createdAt: "2026-08-20T00:00:00.000Z",
      updatedAt: "2026-08-20T00:00:00.000Z"
    } as never);
    vi.mocked(liftAllActiveSuspensions).mockResolvedValue([]);
    vi.mocked(recordMatchResult).mockResolvedValue({
      status: "recorded",
      matchSummary: {} as never,
      previousWinnerId: null,
      previousStatus: "pending",
      previousResultType: "pending",
      previousForfeitParticipantId: null,
      undoOfEventId: null,
      eventId: "event_1"
    });

    render(<DuelWorkflowPanel projectId="project_1" />);
    await settle();

    fireEvent.click(screen.getByText("Tirer une règle au hasard"));
    fireEvent.click(screen.getByText("Tirer 2 joueurs parmi la file"));
    fireEvent.click(screen.getByText("Confirmer le duel"));
    await settle();

    fireEvent.click(screen.getByText("Duel abandonné"));
    await settle();

    expect(vi.mocked(recordMatchResult)).toHaveBeenCalledWith("project_1", "match_1", {
      resultType: "voided"
    });
    expect(
      screen.getByText((_, element) => element?.textContent === "Règle en cours : Best of 1")
    ).toBeInTheDocument();
    expect(screen.getByText("Tirer 2 joueurs parmi la file")).toBeInTheDocument();
  });

  it("toggles between the draw interface and the always-accessible participant list", async () => {
    setUpTwoJoinedPlayers();
    vi.mocked(updateParticipantStatus).mockResolvedValue(null);
    vi.mocked(banParticipant).mockResolvedValue(null);

    render(<DuelWorkflowPanel projectId="project_1" />);
    await settle();

    fireEvent.click(screen.getByText("Voir les participants"));
    await settle();

    const overlay = screen.getByLabelText("Participants (aperçu duel)");
    expect(within(overlay).getByText("Aline")).toBeInTheDocument();
    expect(within(overlay).getByText("Boris")).toBeInTheDocument();

    fireEvent.click(screen.getByText("Retour au tirage"));
    await settle();

    expect(screen.getByText("Tirer une règle au hasard")).toBeInTheDocument();
  });
});
