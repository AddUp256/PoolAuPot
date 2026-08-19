import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { InstallationSettingsPanel } from "./App";
import {
  getInstallationAcquisitionMode,
  setInstallationAcquisitionMode
} from "./infrastructure/localPersistence";

// UX-R11: "Mon installation" picks which tool (direct, Streamer.bot,
// Mix It Up) this machine expects to relay chat/queue commands from --
// a local-only, never-synced setting. See
// docs/ux-corrective-roadmap.md UX-R11.

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
  invoke: vi.fn()
}));

vi.mock("./infrastructure/localPersistence", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./infrastructure/localPersistence")>();
  return {
    ...actual,
    getInstallationAcquisitionMode: vi.fn().mockResolvedValue("direct"),
    setInstallationAcquisitionMode: vi.fn().mockResolvedValue("streamerbot")
  };
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

describe("InstallationSettingsPanel", () => {
  it("loads and highlights the current acquisition mode", async () => {
    render(<InstallationSettingsPanel />);
    await settle();

    const directButton = screen.getByText("Direct (Twitch/YouTube intégré)");
    expect(directButton.className).toContain("selected");
  });

  it("switching mode calls the backend and reflects the new selection", async () => {
    render(<InstallationSettingsPanel />);
    await settle();

    fireEvent.click(screen.getByText("Streamer.bot"));
    await settle();

    expect(vi.mocked(setInstallationAcquisitionMode)).toHaveBeenCalledWith("streamerbot");
    expect(screen.getByText("Streamer.bot").className).toContain("selected");
    expect(screen.getByText(/Source réglée sur Streamer\.bot/)).toBeInTheDocument();
  });

  it("shows a web-preview note instead of a fake success when saving fails silently", async () => {
    vi.mocked(setInstallationAcquisitionMode).mockResolvedValueOnce(null);
    vi.mocked(getInstallationAcquisitionMode).mockResolvedValueOnce("direct");

    render(<InstallationSettingsPanel />);
    await settle();

    fireEvent.click(screen.getByText("Mix It Up"));
    await settle();

    expect(screen.getByText("Indisponible en prévisualisation web.")).toBeInTheDocument();
  });
});
