import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import {
  activatePanicMode,
  banParticipant,
  deactivatePanicMode,
  getPanicMode,
  listActiveProjectBanEvents,
  listProjectMatches,
  listProjectParticipants,
  recordMatchResult,
  replaceMatchParticipant,
  undoMatchResult,
  type BanEventSummary,
  type LocalParticipantSummary,
  type MatchSummary
} from "./infrastructure/localPersistence";

// UX-R14: a single continuous session chaining several real operator
// actions (record a result, undo it, ban a participant, replace a
// no-show, PANIC/resume), each mutation feeding back through the same
// refreshPersistenceHealth() cycle the real app uses -- proving state
// actually flows end-to-end across panels within one session, not just
// that each feature works in isolation (already covered by the
// per-feature test files this mirrors). The mission's original §80
// scenario list (A-J) was only ever in the initiating chat message, not
// persisted to a project file, so it is not available verbatim in this
// session's context after compaction -- this is the closest honest
// reconstruction, built from the app's actual critical user journey, not
// a checklist against the original scenario letters. See
// docs/ux-corrective-roadmap.md UX-R14.

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
  invoke: vi.fn()
}));

function participant(id: string, displayName: string): LocalParticipantSummary {
  return {
    id,
    projectId: "project_poolaupot",
    displayName,
    normalizedGameName: displayName.toLowerCase(),
    status: "active",
    createdAt: "2026-08-19T10:00:00.000Z",
    updatedAt: "2026-08-19T10:00:00.000Z",
    identityCount: 0,
    penaltyPoints: 0
  };
}

function createFakeBackend() {
  let participants: LocalParticipantSummary[] = [
    participant("participant_mistral", "Mistral"),
    participant("participant_iris", "Iris"),
    participant("participant_nova", "Nova")
  ];
  let matches: MatchSummary[] = [
    {
      id: "match_1",
      projectId: "project_poolaupot",
      seasonId: null,
      participantAId: "participant_mistral",
      participantADisplayName: "Mistral",
      participantBId: "participant_iris",
      participantBDisplayName: "Iris",
      winnerId: null,
      winnerDisplayName: null,
      resultType: "pending",
      forfeitParticipantId: null,
      forfeitParticipantDisplayName: null,
      status: "pending",
      source: "manual",
      createdAt: "2026-08-19T10:00:00.000Z",
      updatedAt: "2026-08-19T10:00:00.000Z"
    }
  ];
  const banEvents: BanEventSummary[] = [];

  return {
    participants: () => participants,
    matches: () => matches,
    listProjectParticipants: async () => participants,
    listProjectMatches: async () => matches,
    listActiveProjectBanEvents: async () => banEvents,
    recordMatchResult: async (
      _projectId: string,
      matchId: string,
      input: { resultType: string; winnerId?: string | null }
    ) => {
      const previous = matches.find((match) => match.id === matchId);
      if (!previous) {
        throw new Error("unknown match");
      }
      const winner = participants.find((p) => p.id === input.winnerId);
      const updated: MatchSummary = {
        ...previous,
        status: "completed",
        resultType: input.resultType as MatchSummary["resultType"],
        winnerId: input.winnerId ?? null,
        winnerDisplayName: winner?.displayName ?? null
      };
      matches = matches.map((match) => (match.id === matchId ? updated : match));
      return {
        status: "recorded" as const,
        matchSummary: updated,
        previousWinnerId: previous.winnerId,
        previousStatus: previous.status,
        previousResultType: previous.resultType,
        previousForfeitParticipantId: previous.forfeitParticipantId,
        undoOfEventId: null,
        eventId: "event_record_1"
      };
    },
    undoMatchResult: async (_projectId: string, matchId: string) => {
      const current = matches.find((match) => match.id === matchId);
      if (!current) {
        throw new Error("unknown match");
      }
      const reverted: MatchSummary = {
        ...current,
        status: "pending",
        resultType: "pending",
        winnerId: null,
        winnerDisplayName: null
      };
      matches = matches.map((match) => (match.id === matchId ? reverted : match));
      return {
        status: "undone" as const,
        matchSummary: reverted,
        previousWinnerId: current.winnerId,
        previousStatus: current.status,
        previousResultType: current.resultType,
        previousForfeitParticipantId: current.forfeitParticipantId,
        undoOfEventId: "event_record_1",
        eventId: "event_undo_1"
      };
    },
    replaceMatchParticipant: async (
      _projectId: string,
      matchId: string,
      absentParticipantId: string,
      replacementParticipantId: string
    ) => {
      const current = matches.find((match) => match.id === matchId);
      const replacement = participants.find((p) => p.id === replacementParticipantId);
      if (!current || !replacement) {
        throw new Error("unknown match or participant");
      }
      const updated: MatchSummary =
        current.participantAId === absentParticipantId
          ? { ...current, participantAId: replacementParticipantId, participantADisplayName: replacement.displayName }
          : { ...current, participantBId: replacementParticipantId, participantBDisplayName: replacement.displayName };
      matches = matches.map((match) => (match.id === matchId ? updated : match));
      return {
        matchSummary: updated,
        absentParticipantId,
        replacementParticipantId,
        eventId: "event_replace_1"
      };
    },
    banParticipant: async (
      _projectId: string,
      participantId: string,
      scope: "project" | "season",
      seasonId: string | null,
      reason: string | null
    ) => {
      const current = participants.find((p) => p.id === participantId);
      if (!current) {
        throw new Error("unknown participant");
      }
      const updated: LocalParticipantSummary = { ...current, status: "banned" };
      participants = participants.map((p) => (p.id === participantId ? updated : p));
      return {
        status: "banned" as const,
        participant: updated,
        banEvent: {
          id: "ban_1",
          projectId: "project_poolaupot",
          participantId,
          seasonId,
          scope,
          reason,
          createdAt: "2026-08-19T10:00:00.000Z",
          actorId: "user_creator",
          installationId: "install_local",
          liftedAt: null
        }
      };
    }
  };
}

const backend = createFakeBackend();

vi.mock("./infrastructure/localPersistence", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./infrastructure/localPersistence")>();
  return {
    ...actual,
    listLocalProjects: vi.fn().mockResolvedValue([
      {
        id: "project_poolaupot",
        name: "Championnat ouvert Yu-Gi-Oh! 2026",
        localState: "active",
        syncMode: "manual",
        updatedAt: "2026-08-19T10:00:00.000Z",
        seasonCount: 1,
        participantCount: 3,
        eventCount: 5
      }
    ]),
    listProjectParticipants: vi.fn(),
    listProjectMatches: vi.fn(),
    listActiveProjectBanEvents: vi.fn(),
    recordMatchResult: vi.fn(),
    undoMatchResult: vi.fn(),
    replaceMatchParticipant: vi.fn(),
    banParticipant: vi.fn(),
    getPanicMode: vi.fn(),
    activatePanicMode: vi.fn(),
    deactivatePanicMode: vi.fn()
  };
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

function participantRow(name: string): HTMLElement {
  const cell = screen.getAllByText(name).find((element) => element.tagName === "TD");
  if (!cell) {
    throw new Error(`participant row for ${name} not found`);
  }
  return cell.closest("tr") as HTMLElement;
}

function matchListItem(): HTMLElement {
  const strong = screen.getAllByText((_, element) => element?.tagName === "STRONG" && /Mistral|Nova/.test(element.textContent ?? ""));
  const match = strong[0]?.closest("li");
  if (!match) {
    throw new Error("match row not found");
  }
  return match as HTMLElement;
}

describe("Full operator session (UX-R14)", () => {
  it("carries state correctly across a whole run: result, undo, ban, no-show replacement, and PANIC", async () => {
    vi.mocked(listProjectParticipants).mockImplementation(backend.listProjectParticipants);
    vi.mocked(listProjectMatches).mockImplementation(backend.listProjectMatches);
    vi.mocked(listActiveProjectBanEvents).mockImplementation(backend.listActiveProjectBanEvents);
    vi.mocked(recordMatchResult).mockImplementation(backend.recordMatchResult as never);
    vi.mocked(undoMatchResult).mockImplementation(backend.undoMatchResult as never);
    vi.mocked(replaceMatchParticipant).mockImplementation(backend.replaceMatchParticipant as never);
    vi.mocked(banParticipant).mockImplementation(backend.banParticipant as never);
    vi.mocked(getPanicMode).mockResolvedValue(false);
    vi.mocked(activatePanicMode).mockResolvedValue(true);
    vi.mocked(deactivatePanicMode).mockResolvedValue(true);

    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Ouvrir"));
    await settle();

    // 1. Record a win for Mistral on the pending match.
    fireEvent.click(screen.getByLabelText("Victoire Mistral"));
    await settle();

    expect(matchListItem().textContent).toContain("Victoire Mistral");
    expect(screen.getByText("Victoire Mistral enregistrée")).toBeInTheDocument();

    // 2. Undo it -- the match returns to pending, freeing up the no-show
    // control again.
    fireEvent.click(screen.getByLabelText("Annuler la dernière correction"));
    await settle();

    expect(matchListItem().textContent).toContain("À saisir");

    // 3. Ban Mistral project-wide via the one-click status button.
    const mistralRow = participantRow("Mistral");
    fireEvent.click(within(mistralRow).getByLabelText("Bannir Mistral"));
    await settle();

    expect(vi.mocked(banParticipant)).toHaveBeenCalledWith(
      "project_poolaupot",
      "participant_mistral",
      "project",
      null,
      null
    );
    expect(backend.participants().find((p) => p.id === "participant_mistral")?.status).toBe(
      "banned"
    );

    // 4. Mistral is still technically seated in match_1 (banning doesn't
    // retroactively pull her out of an already-drawn match) -- replace her
    // with Nova, the only eligible active substitute, without touching
    // Iris.
    const noShowControl = screen.getByLabelText(
      "Remplacer un participant absent - Mistral vs Iris"
    );
    fireEvent.change(within(noShowControl).getByLabelText("Absent"), {
      target: { value: "participant_mistral" }
    });
    fireEvent.click(within(noShowControl).getByText("Remplacer"));
    await settle();

    expect(vi.mocked(replaceMatchParticipant)).toHaveBeenCalledWith(
      "project_poolaupot",
      "match_1",
      "participant_mistral",
      "participant_nova"
    );
    const updatedMatch = backend.matches()[0];
    expect(updatedMatch.participantAId).toBe("participant_nova");
    expect(updatedMatch.participantBId).toBe("participant_iris");

    // 5. PANIC, then resume -- purely a UI/flag round trip, no data lost
    // from the session above.
    fireEvent.click(screen.getByLabelText("PANIC — suspendre les automatisations externes"));
    await settle();

    expect(
      screen.getByText(/les commandes venues de l'API locale/)
    ).toBeInTheDocument();

    fireEvent.click(screen.getByLabelText("Reprendre les automatisations externes"));
    await settle();

    expect(
      screen.queryByText(/les commandes venues de l'API locale/)
    ).toBeNull();
    // The match and ban state from earlier in the session are untouched by
    // the PANIC round trip.
    expect(backend.matches()[0].participantAId).toBe("participant_nova");
    expect(backend.participants().find((p) => p.id === "participant_mistral")?.status).toBe(
      "banned"
    );
  });
});
