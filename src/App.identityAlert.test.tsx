import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import {
  listIdentityLinkRequests,
  listLocalProjects,
  resolveIdentityLinkRequest
} from "./infrastructure/localPersistence";

// UX-R10: identity-link decisions already existed one click away
// (ParticipantPanel's inline approve/reject), but nothing surfaced them
// above the fold in the Control Room. This proves the new banner shows
// up and resolves through the same handler.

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
        participantCount: 8,
        eventCount: 12
      }
    ]),
    listIdentityLinkRequests: vi.fn().mockResolvedValue([
      {
        id: "request_1",
        projectId: "project_poolaupot",
        participantId: "participant_dragonygo",
        participantDisplayName: "DragonYGo",
        platform: "twitch",
        stablePlatformId: "12345",
        displayName: "dragon_twitch",
        normalizedGameName: "dragonygo",
        status: "pending",
        requestedAt: "2026-08-19T10:00:00.000Z"
      }
    ]),
    resolveIdentityLinkRequest: vi.fn().mockResolvedValue({
      status: "resolved",
      request: { id: "request_1" },
      participant: null,
      eventId: "event_resolved"
    })
  };
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

describe("Identity decision alert banner (UX-R10)", () => {
  it("shows pending identity-link requests above the fold in the Control Room, and resolves them in one click", async () => {
    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Ouvrir"));
    await settle();

    const banner = screen.getByLabelText("Décisions d'identité en attente");
    expect(banner).toBeInTheDocument();
    expect(banner.textContent).toContain("dragon_twitch");
    expect(banner.textContent).toContain("DragonYGo");

    fireEvent.click(within(banner).getByLabelText("Valider dragon_twitch"));

    await settle();
    expect(vi.mocked(resolveIdentityLinkRequest)).toHaveBeenCalledWith(
      "project_poolaupot",
      "request_1",
      "approve"
    );
  });

  it("does not render the banner when there are no pending requests", async () => {
    vi.mocked(listIdentityLinkRequests).mockResolvedValue([]);
    vi.mocked(listLocalProjects).mockResolvedValue([
      {
        id: "project_poolaupot",
        name: "Championnat ouvert Yu-Gi-Oh! 2026",
        localState: "active",
        syncMode: "manual",
        updatedAt: "2026-08-19T10:00:00.000Z",
        seasonCount: 1,
        participantCount: 8,
        eventCount: 12
      }
    ]);

    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Ouvrir"));
    await settle();

    expect(screen.queryByLabelText("Décisions d'identité en attente")).toBeNull();
  });
});
