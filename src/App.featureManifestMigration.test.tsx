import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import {
  getInstallationAcquisitionMode,
  getProjectAutomationRules,
  getProjectFeatureManifest,
  updateProjectFeatureManifest,
  type ProjectFeatureManifest
} from "./infrastructure/localPersistence";

// UX-R15: a project created before the Feature Manifest existed has
// configuredAt: null. Previously this silently fell back to "everything
// on" in memory with nothing persisted; now it's auto-migrated to a
// deduced configuration once, with a one-time notice pointing at
// Administration to review it. See docs/ux-corrective-roadmap.md UX-R15
// and src/domain/featureManifestMigration.ts.

function manifest(overrides: Partial<ProjectFeatureManifest>): ProjectFeatureManifest {
  return {
    schemaVersion: 1,
    configuredAt: null,
    seasons: true,
    publicLeaderboard: true,
    registration: { manual: true, csv: true, twitch: true, youtube: true },
    queue: true,
    draw: {
      weighted: true,
      weightedStructured: true,
      bracket: true,
      swiss: true,
      roundRobin: true,
      doubleRoundRobin: true,
      singleElimination: true,
      doubleElimination: true,
      pools: true,
      seeding: true,
      teams: true,
      draft: true
    },
    allowDrawSystemSwitch: true,
    secondaryDraws: true,
    chainedDraws: true,
    dice: true,
    obs: true,
    chatAutomation: true,
    externalAutomation: { streamerBot: true, mixItUp: true },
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
        participantCount: 3,
        eventCount: 5
      }
    ]),
    getProjectFeatureManifest: vi.fn(),
    getProjectAutomationRules: vi.fn(),
    getInstallationAcquisitionMode: vi.fn(),
    updateProjectFeatureManifest: vi.fn()
  };
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(getProjectAutomationRules).mockResolvedValue({
    projectId: "project_poolaupot",
    ruleCount: 0,
    enabledCount: 0,
    updatedAt: null,
    rules: []
  });
  vi.mocked(getInstallationAcquisitionMode).mockResolvedValue("direct");
});

async function openControlRoom() {
  render(<App />);
  await settle();

  fireEvent.click(screen.getByText("Ouvrir"));
  await settle();
}

describe("Existing-project migration (UX-R15)", () => {
  it("auto-migrates an unconfigured project once, deducing OBS and Streamer.bot from real signals", async () => {
    vi.mocked(getProjectFeatureManifest).mockResolvedValue(manifest({ configuredAt: null }));
    vi.mocked(getProjectAutomationRules).mockResolvedValue({
      projectId: "project_poolaupot",
      ruleCount: 1,
      enabledCount: 1,
      updatedAt: null,
      rules: [
        {
          id: "rule_1",
          label: "Switch scene",
          enabled: true,
          trigger: "draw.completed",
          actions: [{ id: "a1", kind: "obs.scene.switch", sceneName: "Tirage live" }]
        }
      ]
    });
    vi.mocked(getInstallationAcquisitionMode).mockResolvedValue("streamerbot");
    vi.mocked(updateProjectFeatureManifest).mockImplementation(async (_projectId, next) => ({
      status: "updated",
      manifest: { ...next, configuredAt: "2026-08-19T12:00:00.000Z" },
      eventId: "event_migration_1"
    }));

    await openControlRoom();

    expect(vi.mocked(updateProjectFeatureManifest)).toHaveBeenCalledWith(
      "project_poolaupot",
      expect.objectContaining({
        configuredAt: null,
        obs: true,
        externalAutomation: { streamerBot: true, mixItUp: false },
        draw: expect.objectContaining({ weighted: true, bracket: false })
      })
    );
    expect(
      screen.getByText(/Configuration initiale déduite pour ce projet existant/)
    ).toBeInTheDocument();
  });

  it("does not re-migrate a project that already has a configured manifest", async () => {
    vi.mocked(getProjectFeatureManifest).mockResolvedValue(
      manifest({ configuredAt: "2026-08-01T00:00:00.000Z" })
    );

    await openControlRoom();

    expect(vi.mocked(updateProjectFeatureManifest)).not.toHaveBeenCalled();
    expect(
      screen.queryByText(/Configuration initiale déduite pour ce projet existant/)
    ).toBeNull();
  });
});
