import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import {
  activatePanicMode,
  deactivatePanicMode,
  getPanicMode,
  listProjectMatches,
  listProjectParticipants,
  replaceMatchParticipant
} from "./infrastructure/localPersistence";

// UX-R13: "remplacer un joueur absent conserve l'autre joueur du match" and
// "PANIC suspend sans perte de données puis Reprendre restaure l'état" --
// see docs/ux-corrective-roadmap.md UX-R13.

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
  invoke: vi.fn()
}));

function participant(id: string, displayName: string) {
  return {
    id,
    projectId: "project_poolaupot",
    displayName,
    normalizedGameName: displayName.toLowerCase(),
    status: "active" as const,
    createdAt: "2026-08-19T10:00:00.000Z",
    updatedAt: "2026-08-19T10:00:00.000Z",
    identityCount: 0,
    penaltyPoints: 0
  };
}

const pendingMatch = {
  id: "match_1",
  projectId: "project_poolaupot",
  seasonId: null,
  participantAId: "participant_mistral",
  participantADisplayName: "Mistral",
  participantBId: "participant_iris",
  participantBDisplayName: "Iris",
  winnerId: null,
  winnerDisplayName: null,
  resultType: "pending" as const,
  forfeitParticipantId: null,
  forfeitParticipantDisplayName: null,
  status: "pending" as const,
  source: "manual",
  createdAt: "2026-08-19T10:00:00.000Z",
  updatedAt: "2026-08-19T10:00:00.000Z"
};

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
    replaceMatchParticipant: vi.fn(),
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

async function openControlRoom() {
  render(<App />);
  await settle();

  fireEvent.click(screen.getByText("Ouvrir"));
  await settle();
}

describe("No-show replacement (UX-R13)", () => {
  it("swaps the absent participant and keeps the other side of the match", async () => {
    vi.mocked(listProjectParticipants).mockResolvedValue([
      participant("participant_mistral", "Mistral"),
      participant("participant_iris", "Iris"),
      participant("participant_nova", "Nova")
    ]);
    vi.mocked(listProjectMatches).mockResolvedValue([pendingMatch]);
    vi.mocked(getPanicMode).mockResolvedValue(false);
    vi.mocked(replaceMatchParticipant).mockResolvedValue({
      matchSummary: { ...pendingMatch, participantBId: "participant_nova", participantBDisplayName: "Nova" },
      absentParticipantId: "participant_iris",
      replacementParticipantId: "participant_nova",
      eventId: "event_replace_1"
    });

    await openControlRoom();

    const control = screen.getByLabelText(
      "Remplacer un participant absent - Mistral vs Iris"
    );
    // Nova is the only participant not already in this match, so it's the
    // sole option -- the default absent side is participantA (Mistral); pick
    // Iris instead to prove the *other* side (Mistral) is left untouched.
    fireEvent.change(within(control).getByLabelText("Absent"), {
      target: { value: "participant_iris" }
    });

    fireEvent.click(within(control).getByText("Remplacer"));
    await settle();

    expect(vi.mocked(replaceMatchParticipant)).toHaveBeenCalledWith(
      "project_poolaupot",
      "match_1",
      "participant_iris",
      "participant_nova"
    );
    expect(screen.getByText(/Remplacement effectué - Mistral vs Nova/)).toBeInTheDocument();
  });

  it("does not render a replacement control when no eligible substitute exists", async () => {
    vi.mocked(listProjectParticipants).mockResolvedValue([
      participant("participant_mistral", "Mistral"),
      participant("participant_iris", "Iris")
    ]);
    vi.mocked(listProjectMatches).mockResolvedValue([pendingMatch]);
    vi.mocked(getPanicMode).mockResolvedValue(false);

    await openControlRoom();

    expect(
      screen.queryByLabelText("Remplacer un participant absent - Mistral vs Iris")
    ).toBeNull();
  });
});

describe("PANIC control (UX-R13)", () => {
  it("suspends external automations and resumes without any data loss", async () => {
    vi.mocked(listProjectParticipants).mockResolvedValue([]);
    vi.mocked(listProjectMatches).mockResolvedValue([]);
    vi.mocked(getPanicMode).mockResolvedValue(false);
    vi.mocked(activatePanicMode).mockResolvedValue(true);
    vi.mocked(deactivatePanicMode).mockResolvedValue(true);

    await openControlRoom();

    expect(
      screen.queryByText(/Automatisations externes suspendues/)
    ).toBeNull();

    fireEvent.click(screen.getByLabelText("PANIC — suspendre les automatisations externes"));
    await settle();

    expect(vi.mocked(activatePanicMode)).toHaveBeenCalled();
    expect(
      screen.getByText(/les commandes venues de l'API locale/)
    ).toBeInTheDocument();

    fireEvent.click(screen.getByLabelText("Reprendre les automatisations externes"));
    await settle();

    expect(vi.mocked(deactivatePanicMode)).toHaveBeenCalled();
    expect(screen.queryByText(/les commandes venues de l'API locale/)).toBeNull();
    expect(
      screen.getByLabelText("PANIC — suspendre les automatisations externes")
    ).toBeInTheDocument();
  });

  it("loads the current panic state on mount instead of always starting inactive", async () => {
    vi.mocked(listProjectParticipants).mockResolvedValue([]);
    vi.mocked(listProjectMatches).mockResolvedValue([]);
    vi.mocked(getPanicMode).mockResolvedValue(true);

    await openControlRoom();

    expect(screen.getByLabelText("Reprendre les automatisations externes")).toBeInTheDocument();
  });
});
