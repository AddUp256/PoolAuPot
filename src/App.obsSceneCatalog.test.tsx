import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { fetchObsSceneCatalog } from "./infrastructure/localPersistence";

// UX-R12: obs.rs already had a working connect/authenticate handshake; this
// verifies the automation panel's OBS sync button now lists the operator's
// real scenes/sources instead of only ever syncing the hand-written mock
// catalog. See docs/ux-corrective-roadmap.md UX-R12.

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
  invoke: vi.fn()
}));

vi.mock("./infrastructure/localPersistence", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./infrastructure/localPersistence")>();
  return {
    ...actual,
    fetchObsSceneCatalog: vi.fn()
  };
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function openDemoProject() {
  render(<App />);
  await settle();

  fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
  await settle();
}

describe("Real OBS scene catalog sync (UX-R12)", () => {
  it("lists real scenes and sources returned by OBS and marks the catalog live", async () => {
    vi.mocked(fetchObsSceneCatalog).mockResolvedValue([
      { name: "Stream principal", sources: ["Camera", "Chat"] },
      { name: "Tirage live", sources: ["Overlay tirage"] }
    ]);

    await openDemoProject();

    const syncButton = screen.getByLabelText("Synchroniser le catalogue de scènes OBS");
    fireEvent.click(syncButton);
    await settle();

    expect(vi.mocked(fetchObsSceneCatalog)).toHaveBeenCalled();

    const catalogCard = syncButton.closest(".automation-obs-catalog");
    expect(catalogCard).not.toBeNull();
    expect(within(catalogCard as HTMLElement).getByText("Live")).toBeInTheDocument();
    expect(
      within(catalogCard as HTMLElement).getByText(/2 scène\(s\) · 3 source\(s\)/)
    ).toBeInTheDocument();
  });

  it("surfaces an honest error instead of a fake catalog when OBS rejects the connection", async () => {
    vi.mocked(fetchObsSceneCatalog).mockRejectedValue(
      new Error("timed out connecting to OBS WebSocket")
    );

    await openDemoProject();

    fireEvent.click(screen.getByLabelText("Synchroniser le catalogue de scènes OBS"));
    await settle();

    expect(
      screen.getByText("Connexion OBS impossible : timed out connecting to OBS WebSocket")
    ).toBeInTheDocument();
  });

  it("falls back to the mock catalog in web-preview instead of pretending OBS is reachable", async () => {
    vi.mocked(fetchObsSceneCatalog).mockResolvedValue(null);

    await openDemoProject();

    const syncButton = screen.getByLabelText("Synchroniser le catalogue de scènes OBS");
    fireEvent.click(syncButton);
    await settle();

    const automationPanel = syncButton.closest(".panel");
    expect(automationPanel).not.toBeNull();
    expect(
      within(automationPanel as HTMLElement).getByText(/Indisponible en prévisualisation web/)
    ).toBeInTheDocument();
  });
});
