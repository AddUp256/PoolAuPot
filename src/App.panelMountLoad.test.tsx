import { render, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  AssetLibraryPanel,
  IntegrationCredentialsPanel,
  SeasonsPanel,
  SyncConflictsPanel,
  SyncPanel,
  SyncPresencePanel,
  TemplatesPanel
} from "./App";
import { getProjectSyncMode, waitForSyncNotification } from "./infrastructure/localPersistence";

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
  invoke: vi.fn()
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn()
}));

vi.mock("./infrastructure/localPersistence", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./infrastructure/localPersistence")>();
  return {
    ...actual,
    isTauriRuntime: () => true,
    allowAssetFolder: vi.fn().mockResolvedValue(undefined),
    readIntegrationSecret: vi.fn(async (namespace: string, key: string) => {
      if (namespace === "twitch" && key === "clientId") return "already-configured-value";
      if (namespace === "sync" && key === "baseUrl") return "http://sync.example:8787";
      return null;
    }),
    getProjectSyncMode: vi.fn().mockResolvedValue("automatic"),
    getProjectAssetLinks: vi.fn().mockResolvedValue({
      projectId: "project_poolaupot",
      links: [
        {
          slotId: "leaderboard.win",
          filePath: "C:/emotes/leaderboard.win.png",
          updatedAt: "2026-01-01T00:00:00.000Z"
        }
      ]
    }),
    listProjectSeasons: vi.fn().mockResolvedValue([
      {
        id: "season_ygo_2026",
        projectId: "project_poolaupot",
        name: "Championnat ouvert Yu-Gi-Oh! 2026",
        status: "active",
        startsAt: null,
        endsAt: null,
        createdAt: "2026-01-01T00:00:00.000Z",
        updatedAt: "2026-01-01T00:00:00.000Z"
      }
    ]),
    listLocalProjectTemplates: vi.fn().mockResolvedValue([
      {
        fileName: "PoolAuPot-2026-01-01T00-00-00.000Z.poolaupot.template.json",
        path: "C:/fake/exports/PoolAuPot-2026-01-01T00-00-00.000Z.poolaupot.template.json",
        bytes: 1024
      }
    ]),
    listPendingSyncConflicts: vi.fn().mockResolvedValue([
      {
        id: "conflict_1",
        projectId: "project_poolaupot",
        entityKey: "participant:participant_dragonygo",
        localEventId: "event_local_1",
        localEventType: "participant.status.changed",
        localPayload: { participantId: "participant_dragonygo", nextStatus: "banned" },
        remoteEventId: "event_remote_1",
        remoteEventType: "participant.status.changed",
        remotePayload: { participantId: "participant_dragonygo", nextStatus: "deregistered" },
        remoteInstallationId: "install_remote",
        detectedAt: "2026-01-01T00:00:00.000Z",
        status: "pending"
      }
    ]),
    sendSyncPresenceHeartbeat: vi.fn().mockResolvedValue(undefined),
    listSyncPresence: vi.fn().mockResolvedValue([
      { label: "Installation A", lastSeenAt: "2026-01-01T00:00:00.000Z" },
      { label: "Installation B", lastSeenAt: null }
    ]),
    // Never resolves by default -- most tests mount in "automatic" mode,
    // where the realtime-only listener effect never calls this at all.
    // Tests that specifically exercise "realtime" mode override this with
    // mockResolvedValueOnce.
    waitForSyncNotification: vi.fn().mockImplementation(() => new Promise(() => {})),
    pullRemoteEvents: vi.fn().mockResolvedValue({
      receivedCount: 0,
      appliedCount: 0,
      recordedCount: 0
    })
  };
});

describe("IntegrationCredentialsPanel mount load", () => {
  it("shows a Configuré badge for a field that already has a saved secret, and an input for one that doesn't", async () => {
    const { container, getAllByText } = render(<IntegrationCredentialsPanel />);

    await waitFor(() => {
      expect(getAllByText("Configuré").length).toBeGreaterThan(0);
    });

    // Only the Twitch Client ID field was mocked as already configured.
    expect(getAllByText("Configuré")).toHaveLength(1);
    // Every other field should still show its empty input.
    expect(container.querySelectorAll('input[type="text"], input[type="password"]').length).toBeGreaterThan(0);
  });
});

describe("AssetLibraryPanel mount load", () => {
  it("pre-fills a slot from an already-saved asset link instead of showing it as unassigned", async () => {
    const { getByText, queryAllByText } = render(<AssetLibraryPanel />);

    await waitFor(() => {
      expect(getByText("C:/emotes/leaderboard.win.png")).toBeInTheDocument();
    });

    // The other six slots have no saved link and should still read "Non assigné".
    expect(queryAllByText("Non assigné").length).toBe(6);
  });
});

describe("SyncPanel mount load", () => {
  it("shows the Connecté state when a sync server is already configured, instead of the join form", async () => {
    const { getByText, queryByLabelText } = render(<SyncPanel projectId="project_poolaupot" />);

    await waitFor(() => {
      expect(getByText("Connecté")).toBeInTheDocument();
    });

    expect(queryByLabelText("URL du serveur")).toBeNull();
  });

  it("pre-selects the project's already-saved sync mode instead of defaulting to manual", async () => {
    const { getByLabelText } = render(<SyncPanel projectId="project_poolaupot" />);

    await waitFor(() => {
      expect(getByLabelText("Mode de synchronisation")).toHaveValue("automatic");
    });
  });

  it("pulls immediately when a server push-notification arrives in realtime mode, instead of waiting for the interval", async () => {
    vi.mocked(getProjectSyncMode).mockResolvedValueOnce("realtime");
    vi.mocked(waitForSyncNotification)
      .mockResolvedValueOnce(undefined)
      .mockImplementation(() => new Promise(() => {}));

    const { getByText } = render(<SyncPanel projectId="project_poolaupot" />);

    await waitFor(() => {
      expect(
        getByText("0 événement(s) reçu(s) · 0 appliqué(s) · 0 enregistré(s)")
      ).toBeInTheDocument();
    });
  });
});

describe("SeasonsPanel mount load", () => {
  it("lists the project's seasons fetched on mount", async () => {
    const { getByText } = render(<SeasonsPanel projectId="project_poolaupot" />);

    await waitFor(() => {
      expect(getByText("Championnat ouvert Yu-Gi-Oh! 2026")).toBeInTheDocument();
    });
  });
});

describe("SyncConflictsPanel mount load", () => {
  it("lists pending conflicts fetched on mount", async () => {
    const { getByText } = render(<SyncConflictsPanel projectId="project_poolaupot" />);

    await waitFor(() => {
      expect(getByText("participant:participant_dragonygo")).toBeInTheDocument();
    });
  });
});

describe("SyncPresencePanel mount load", () => {
  it("lists installations fetched on mount, including one that never sent a heartbeat", async () => {
    const { getByText } = render(<SyncPresencePanel projectId="project_poolaupot" />);

    await waitFor(() => {
      expect(getByText("Installation A")).toBeInTheDocument();
    });

    expect(getByText("Installation B")).toBeInTheDocument();
    expect(getByText("Jamais connecté")).toBeInTheDocument();
  });
});

describe("TemplatesPanel mount load", () => {
  it("lists local templates fetched on mount", async () => {
    const { getByText } = render(
      <TemplatesPanel
        projectId="project_poolaupot"
        projectName="PoolAuPot"
        onProjectCreated={() => {}}
      />
    );

    await waitFor(() => {
      expect(
        getByText("PoolAuPot-2026-01-01T00-00-00.000Z.poolaupot.template.json")
      ).toBeInTheDocument();
    });
  });
});
