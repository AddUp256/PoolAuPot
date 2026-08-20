import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import {
  banParticipant,
  joinParticipantToQueue,
  suspendParticipant,
  updateParticipantStatus
} from "./infrastructure/localPersistence";

// Requested after launch: the "État" column's dropdown was replaced with
// one-click buttons for join / actif / suspendu 1 tour / suspendu 1 tour
// avec pénalité / banni. See docs/ux-corrective-roadmap.md.

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
  invoke: vi.fn()
}));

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
        participantCount: 1,
        eventCount: 1
      }
    ]),
    listProjectParticipants: vi.fn().mockResolvedValue([
      {
        id: "participant_dragonygo",
        projectId: "project_poolaupot",
        displayName: "DragonYGo",
        normalizedGameName: "dragonygo",
        status: "active",
        createdAt: "2026-08-19T10:00:00.000Z",
        updatedAt: "2026-08-19T10:00:00.000Z",
        identityCount: 1,
        penaltyPoints: 0
      }
    ]),
    joinParticipantToQueue: vi.fn(),
    suspendParticipant: vi.fn(),
    banParticipant: vi.fn(),
    updateParticipantStatus: vi.fn()
  };
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

function participantTableRow(): HTMLElement {
  const cell = screen.getAllByText("DragonYGo").find((element) => element.tagName === "TD");
  if (!cell) {
    throw new Error("participant table cell not found");
  }
  return cell.closest("tr") as HTMLElement;
}

async function openControlRoom() {
  render(<App />);
  await settle();

  fireEvent.click(screen.getByText("Ouvrir"));
  await settle();
}

describe("One-click participant status buttons", () => {
  it("Join adds the participant to the current queue", async () => {
    vi.mocked(joinParticipantToQueue).mockResolvedValue({
      status: "joined",
      participant: {
        id: "participant_dragonygo",
        projectId: "project_poolaupot",
        displayName: "DragonYGo",
        normalizedGameName: "dragonygo",
        status: "active",
        createdAt: "2026-08-19T10:00:00.000Z",
        updatedAt: "2026-08-19T10:00:00.000Z",
        identityCount: 1,
        penaltyPoints: 0
      },
      queueEntry: {
        id: "queue_entry_1",
        queueId: "queue_1",
        projectId: "project_poolaupot",
        seasonId: "season_ygo_2026",
        participantId: "participant_dragonygo",
        participantDisplayName: "DragonYGo",
        state: "active",
        joinedAt: "2026-08-19T10:00:00.000Z",
        leftAt: null,
        source: "manual"
      }
    });

    await openControlRoom();

    const row = participantTableRow();
    fireEvent.click(within(row).getByLabelText("DragonYGo rejoint la file"));
    await settle();

    expect(vi.mocked(joinParticipantToQueue)).toHaveBeenCalledWith(
      "project_poolaupot",
      "participant_dragonygo"
    );
    expect(screen.getByText("DragonYGo : ajouté à la file")).toBeInTheDocument();
  });

  it("Actif calls updateParticipantStatus with active", async () => {
    vi.mocked(updateParticipantStatus).mockResolvedValue({
      status: "updated",
      previousStatus: "suspended",
      participant: {
        id: "participant_dragonygo",
        projectId: "project_poolaupot",
        displayName: "DragonYGo",
        normalizedGameName: "dragonygo",
        status: "active",
        createdAt: "2026-08-19T10:00:00.000Z",
        updatedAt: "2026-08-19T10:00:00.000Z",
        identityCount: 1,
        penaltyPoints: 0
      },
      eventId: "event_status_1"
    });

    await openControlRoom();

    const row = participantTableRow();
    fireEvent.click(within(row).getByLabelText("Marquer DragonYGo actif"));
    await settle();

    expect(vi.mocked(updateParticipantStatus)).toHaveBeenCalledWith(
      "project_poolaupot",
      "participant_dragonygo",
      "active"
    );
  });

  it("Suspendre calls suspendParticipant with no penalty", async () => {
    vi.mocked(suspendParticipant).mockResolvedValue({
      status: "suspended",
      participant: {
        id: "participant_dragonygo",
        projectId: "project_poolaupot",
        displayName: "DragonYGo",
        normalizedGameName: "dragonygo",
        status: "suspended",
        createdAt: "2026-08-19T10:00:00.000Z",
        updatedAt: "2026-08-19T10:00:00.000Z",
        identityCount: 1,
        penaltyPoints: 0
      },
      suspension: {
        id: "suspension_1",
        projectId: "project_poolaupot",
        participantId: "participant_dragonygo",
        penaltyPoints: 0,
        createdAt: "2026-08-19T10:00:00.000Z",
        actorId: "user_creator",
        installationId: "install_local",
        liftedAt: null
      }
    });

    await openControlRoom();

    const row = participantTableRow();
    fireEvent.click(within(row).getByLabelText("Suspendre DragonYGo pour ce tour"));
    await settle();

    expect(vi.mocked(suspendParticipant)).toHaveBeenCalledWith(
      "project_poolaupot",
      "participant_dragonygo",
      0
    );
    expect(screen.getByText("DragonYGo : suspendu pour ce tour")).toBeInTheDocument();
  });

  it("Suspendre avec pénalité calls suspendParticipant with -1 and shows the penalty note", async () => {
    vi.mocked(suspendParticipant).mockResolvedValue({
      status: "suspended",
      participant: {
        id: "participant_dragonygo",
        projectId: "project_poolaupot",
        displayName: "DragonYGo",
        normalizedGameName: "dragonygo",
        status: "suspended",
        createdAt: "2026-08-19T10:00:00.000Z",
        updatedAt: "2026-08-19T10:00:00.000Z",
        identityCount: 1,
        penaltyPoints: -1
      },
      suspension: {
        id: "suspension_1",
        projectId: "project_poolaupot",
        participantId: "participant_dragonygo",
        penaltyPoints: -1,
        createdAt: "2026-08-19T10:00:00.000Z",
        actorId: "user_creator",
        installationId: "install_local",
        liftedAt: null
      }
    });

    await openControlRoom();

    const row = participantTableRow();
    fireEvent.click(within(row).getByLabelText("Suspendre DragonYGo pour ce tour avec pénalité (-1 point)"));
    await settle();

    expect(vi.mocked(suspendParticipant)).toHaveBeenCalledWith(
      "project_poolaupot",
      "participant_dragonygo",
      -1
    );
    expect(screen.getByText(/pénalité -1 pt/)).toBeInTheDocument();
  });

  it("Bannir calls banParticipant with project scope", async () => {
    vi.mocked(banParticipant).mockResolvedValue({
      status: "banned",
      participant: {
        id: "participant_dragonygo",
        projectId: "project_poolaupot",
        displayName: "DragonYGo",
        normalizedGameName: "dragonygo",
        status: "banned",
        createdAt: "2026-08-19T10:00:00.000Z",
        updatedAt: "2026-08-19T10:00:00.000Z",
        identityCount: 1,
        penaltyPoints: 0
      },
      banEvent: {
        id: "ban_1",
        projectId: "project_poolaupot",
        participantId: "participant_dragonygo",
        seasonId: null,
        scope: "project",
        reason: null,
        createdAt: "2026-08-19T10:00:00.000Z",
        actorId: "user_creator",
        installationId: "install_local",
        liftedAt: null
      }
    });

    await openControlRoom();

    const row = participantTableRow();
    fireEvent.click(within(row).getByLabelText("Bannir DragonYGo"));
    await settle();

    expect(vi.mocked(banParticipant)).toHaveBeenCalledWith(
      "project_poolaupot",
      "participant_dragonygo",
      "project",
      null,
      null
    );
  });

  it("shows a penalty note next to the status badge when penalty points are negative", async () => {
    vi.mocked(banParticipant).mockResolvedValue(null);
    const { listProjectParticipants } = await import("./infrastructure/localPersistence");
    vi.mocked(listProjectParticipants).mockResolvedValue([
      {
        id: "participant_dragonygo",
        projectId: "project_poolaupot",
        displayName: "DragonYGo",
        normalizedGameName: "dragonygo",
        status: "suspended",
        createdAt: "2026-08-19T10:00:00.000Z",
        updatedAt: "2026-08-19T10:00:00.000Z",
        identityCount: 1,
        penaltyPoints: -2
      }
    ]);

    await openControlRoom();

    const row = participantTableRow();
    expect(within(row).getByText("-2 pt")).toBeInTheDocument();
  });
});
