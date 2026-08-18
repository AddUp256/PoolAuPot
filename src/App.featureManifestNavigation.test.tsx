import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { getProjectFeatureManifest, type ProjectFeatureManifest } from "./infrastructure/localPersistence";

function manifest(overrides: Partial<ProjectFeatureManifest>): ProjectFeatureManifest {
  return {
    schemaVersion: 1,
    configuredAt: "2026-08-19T10:00:00.000Z",
    seasons: true,
    publicLeaderboard: true,
    registration: { manual: true, csv: true, twitch: true, youtube: true },
    queue: true,
    draw: {
      weighted: true,
      weightedStructured: true,
      bracket: false,
      swiss: false,
      roundRobin: false,
      doubleRoundRobin: false,
      singleElimination: false,
      doubleElimination: false,
      pools: false,
      seeding: false,
      teams: false,
      draft: false
    },
    allowDrawSystemSwitch: false,
    secondaryDraws: false,
    chainedDraws: false,
    dice: true,
    obs: true,
    chatAutomation: true,
    externalAutomation: { streamerBot: false, mixItUp: false },
    synchronization: true,
    ...overrides
  };
}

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
    getProjectFeatureManifest: vi.fn()
  };
});

async function openOperationalScreen() {
  render(<App />);

  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });

  // "Ouvrir" lands on the Control Room (the default workspace, see
  // docs/ux-corrective-roadmap.md UX-R5) -- unlike "Rejoindre un projet",
  // which now deliberately opens the Administration space instead, since
  // that's where the reused SyncPanel lives.
  fireEvent.click(screen.getByText("Ouvrir"));

  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

describe("Feature-Manifest-driven navigation (UX-R4)", () => {
  it("hides dice, OBS and chat entirely when the manifest turns them off -- not just disables them", async () => {
    vi.mocked(getProjectFeatureManifest).mockResolvedValue(
      manifest({
        dice: false,
        obs: false,
        registration: { manual: true, csv: true, twitch: false, youtube: false }
      })
    );

    await openOperationalScreen();

    await waitFor(() => {
      expect(screen.queryByLabelText("Lancer les dés")).toBeNull();
    });
    expect(screen.queryByLabelText("Lancer de dés")).toBeNull();
    expect(screen.queryByText("Catalogue OBS")).toBeNull();
    expect(screen.queryByText("Commandes mockées")).toBeNull();
    expect(screen.queryByLabelText("Chat")).toBeNull();
  });

  it("shows dice, OBS and chat when the manifest turns them on", async () => {
    vi.mocked(getProjectFeatureManifest).mockResolvedValue(
      manifest({
        dice: true,
        obs: true,
        registration: { manual: true, csv: true, twitch: true, youtube: false }
      })
    );

    await openOperationalScreen();

    await waitFor(() => {
      expect(screen.queryByLabelText("Lancer les dés")).toBeInTheDocument();
    });
    expect(screen.getByLabelText("Lancer de dés")).toBeInTheDocument();
    // Two legitimate matches when OBS is on: the catalog card's own label
    // and the automation readiness checklist entry for it.
    expect(screen.getAllByText("Catalogue OBS").length).toBe(2);
    expect(screen.getByText("Commandes mockées")).toBeInTheDocument();
    expect(screen.getByLabelText("Chat")).toBeInTheDocument();
  });
});
