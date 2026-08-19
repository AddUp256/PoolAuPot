import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import {
  banParticipant,
  liftParticipantBan,
  listActiveProjectBanEvents,
  listProjectSeasons
} from "./infrastructure/localPersistence";

// UX-R10: season-scoped bans -- a genuinely new capability, distinct from
// the pre-existing global project-wide ban (still reachable via the
// status <select>, unchanged). See docs/ux-corrective-roadmap.md UX-R10.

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
        identityCount: 1
      }
    ]),
    listProjectSeasons: vi.fn().mockResolvedValue([
      {
        id: "season_ygo_2026",
        projectId: "project_poolaupot",
        name: "Saison Yu-Gi-Oh! 2026",
        status: "active",
        startsAt: null,
        endsAt: null,
        createdAt: "2026-08-19T10:00:00.000Z",
        updatedAt: "2026-08-19T10:00:00.000Z"
      }
    ]),
    listActiveProjectBanEvents: vi.fn().mockResolvedValue([]),
    banParticipant: vi.fn().mockResolvedValue({
      status: "banned",
      participant: { id: "participant_dragonygo", displayName: "DragonYGo", status: "active" },
      banEvent: {
        id: "ban_1",
        projectId: "project_poolaupot",
        participantId: "participant_dragonygo",
        seasonId: "season_ygo_2026",
        scope: "season",
        reason: null,
        createdAt: "2026-08-19T10:00:00.000Z",
        actorId: "user_creator",
        installationId: "install_local",
        liftedAt: null
      }
    }),
    liftParticipantBan: vi.fn().mockResolvedValue({
      status: "lifted",
      participant: { id: "participant_dragonygo", displayName: "DragonYGo", status: "active" },
      banEvent: {
        id: "ban_1",
        projectId: "project_poolaupot",
        participantId: "participant_dragonygo",
        seasonId: "season_ygo_2026",
        scope: "season",
        reason: null,
        createdAt: "2026-08-19T10:00:00.000Z",
        actorId: "user_creator",
        installationId: "install_local",
        liftedAt: "2026-08-19T10:05:00.000Z"
      }
    })
  };
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

// "DragonYGo" also appears in the Leaderboard panel's <span> rows --
// this finds the Participants table's <td> specifically.
function participantTableRow(): HTMLElement {
  const cell = screen
    .getAllByText("DragonYGo")
    .find((element) => element.tagName === "TD");
  if (!cell) {
    throw new Error("participant table cell not found");
  }
  return cell.closest("tr") as HTMLElement;
}

describe("Season-scope participant ban (UX-R10)", () => {
  it("bans a participant for the selected season, distinct from the existing project-wide ban", async () => {
    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Ouvrir"));
    await settle();

    const row = participantTableRow();
    const banButton = within(row).getByLabelText("Bannir DragonYGo pour cette saison");

    fireEvent.click(banButton);
    await settle();

    expect(vi.mocked(banParticipant)).toHaveBeenCalledWith(
      "project_poolaupot",
      "participant_dragonygo",
      "season",
      "season_ygo_2026",
      null
    );
  });

  it("shows an active ban as a badge with a one-click lift action", async () => {
    vi.mocked(listActiveProjectBanEvents).mockResolvedValue([
      {
        id: "ban_1",
        projectId: "project_poolaupot",
        participantId: "participant_dragonygo",
        seasonId: "season_ygo_2026",
        scope: "season",
        reason: null,
        createdAt: "2026-08-19T10:00:00.000Z",
        actorId: "user_creator",
        installationId: "install_local",
        liftedAt: null
      }
    ]);

    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Ouvrir"));
    await settle();

    const row = participantTableRow();
    expect(within(row).getByText(/Banni · Saison Yu-Gi-Oh! 2026/)).toBeInTheDocument();

    fireEvent.click(within(row).getByText("Lever"));
    await settle();

    expect(vi.mocked(liftParticipantBan)).toHaveBeenCalledWith("project_poolaupot", "ban_1");
  });

  it("does not show the season-ban control when the project has no seasons", async () => {
    vi.mocked(listProjectSeasons).mockResolvedValue([]);

    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Ouvrir"));
    await settle();

    const row = participantTableRow();
    expect(within(row).queryByLabelText("Bannir DragonYGo pour cette saison")).toBeNull();
  });
});
