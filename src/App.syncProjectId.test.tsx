import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { PublicViewPanel, SyncPanel } from "./App";
import { joinSyncServer, publishPublicSnapshot } from "./infrastructure/localPersistence";

// Regression test: SyncPanel, SyncConflictsPanel, SyncPresencePanel and
// PublicViewPanel used to read a module-level `SYNC_PROJECT_ID` constant
// hardcoded to "project_poolaupot" (the seeded demo project's id) instead
// of the real active project's id. Every sync/public-leaderboard action
// for a real project created via the wizard (a different, UUID-based id)
// would silently target the wrong project on the sync server. This
// confirms the fix: each panel now takes a `projectId` prop and uses it,
// proven here with a project id that is NOT "project_poolaupot".

const REAL_PROJECT_ID = "project_real_tournament_7f3a";

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
  invoke: vi.fn()
}));

vi.mock("./infrastructure/localPersistence", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./infrastructure/localPersistence")>();
  return {
    ...actual,
    isTauriRuntime: () => true,
    readIntegrationSecret: vi.fn().mockResolvedValue(null),
    getProjectSyncMode: vi.fn().mockResolvedValue("manual"),
    joinSyncServer: vi.fn().mockResolvedValue(undefined),
    publishPublicSnapshot: vi.fn().mockResolvedValue("http://sync.example:8787/public/projects/x/view")
  };
});

describe("Sync/public-view panels target the real active project (regression)", () => {
  it("SyncPanel joins using the project id passed in via props, not a hardcoded demo id", async () => {
    render(<SyncPanel projectId={REAL_PROJECT_ID} />);

    await waitFor(() => {
      expect(screen.getByLabelText("URL du serveur")).toBeInTheDocument();
    });

    fireEvent.change(screen.getByLabelText("URL du serveur"), {
      target: { value: "http://sync.example:8787" }
    });
    fireEvent.change(screen.getByLabelText("Code d'invitation"), {
      target: { value: "invite-abc" }
    });
    fireEvent.click(screen.getByText("Rejoindre"));

    await waitFor(() => {
      expect(vi.mocked(joinSyncServer)).toHaveBeenCalledWith(
        REAL_PROJECT_ID,
        "http://sync.example:8787",
        "invite-abc",
        "Installation locale"
      );
    });
  });

  it("PublicViewPanel publishes using the project id passed in via props, not a hardcoded demo id", async () => {
    render(
      <PublicViewPanel
        leaderboard={[
          {
            participantId: "participant_1",
            displayName: "Nova",
            played: 1,
            wins: 1,
            draws: 0,
            losses: 0,
            points: 3,
            winRate: 100
          }
        ]}
        projectName="Championnat réel"
        projectId={REAL_PROJECT_ID}
      />
    );

    fireEvent.click(screen.getByText("Publier"));

    await waitFor(() => {
      expect(vi.mocked(publishPublicSnapshot)).toHaveBeenCalledWith(
        REAL_PROJECT_ID,
        expect.objectContaining({ projectName: "Championnat réel" })
      );
    });
  });

  it("shows an explicit empty state instead of silently targeting a project when none is active", () => {
    render(<SyncPanel projectId={null} />);

    expect(screen.getByText("Aucun projet actif.")).toBeInTheDocument();
    expect(screen.queryByLabelText("URL du serveur")).toBeNull();
  });
});
