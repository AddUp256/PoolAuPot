import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { updateProjectFeatureManifest } from "./infrastructure/localPersistence";

// UX-R15: the review/adjust half of the migration story -- an operator
// (whether reviewing an auto-migrated legacy project or just fine-tuning
// what the creation wizard set) can toggle capabilities and save, reusing
// the exact same updateProjectFeatureManifest the wizard itself calls.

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
    updateProjectFeatureManifest: vi.fn()
  };
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

describe("Feature Manifest editor in Administration (UX-R15)", () => {
  it("toggles a capability off and saves the updated manifest", async () => {
    vi.mocked(updateProjectFeatureManifest).mockResolvedValue({
      status: "updated",
      manifest: {
        schemaVersion: 1,
        configuredAt: "2026-08-19T12:30:00.000Z",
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
        obs: false,
        chatAutomation: true,
        externalAutomation: { streamerBot: true, mixItUp: true },
        synchronization: true
      },
      eventId: "event_manifest_1"
    });

    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
    await settle();

    fireEvent.click(screen.getByLabelText("Administration"));
    await settle();

    expect(screen.getByText("Fonctionnalités du projet")).toBeInTheDocument();

    fireEvent.click(screen.getByLabelText("OBS"));
    fireEvent.click(screen.getByText("Sauvegarder"));
    await settle();

    expect(vi.mocked(updateProjectFeatureManifest)).toHaveBeenCalledWith(
      "project_poolaupot",
      expect.objectContaining({ obs: false })
    );
    expect(screen.getByText("Configuration enregistrée")).toBeInTheDocument();
  });
});
