import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "./App";

// UX-R5: the Control Room (day-to-day operation) and Administration
// (identifiers, sync, assets, seasons, templates, diagnostics) are now
// two distinct workspaces instead of one long scrolling page -- see
// docs/ux-corrective-roadmap.md UX-R5. These tests don't need a Tauri
// runtime: every localPersistence call safely no-ops in web-preview
// mode, and the workspace split itself is pure client-side state.

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

describe("Control Room / Administration separation (UX-R5)", () => {
  it("shows no configuration surface in the Control Room, only operational panels", async () => {
    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
    await settle();

    // Operational content is present.
    expect(screen.getByText("Moteur pondéré")).toBeInTheDocument();
    expect(screen.getByLabelText("Dock stream")).toBeInTheDocument();
    // UX-R7: the Stream Dock window trigger is a Control Room concept.
    expect(screen.getByLabelText("Ouvrir le Dock")).toBeInTheDocument();

    // Configuration content -- explicitly called out by the mission
    // (identifiants, sync, assets) -- must not exist in this DOM at all.
    expect(screen.queryByText("Configuration active")).toBeNull();
    expect(screen.queryByText("Identifiants locaux")).toBeNull();
    expect(screen.queryByText("Bibliothèque d'assets locaux")).toBeNull();
    expect(screen.queryByText("Synchronisation multi-organisateurs")).toBeNull();
  });

  it("shows only configuration in Administration, no operational panels", async () => {
    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
    await settle();

    fireEvent.click(screen.getByLabelText("Administration"));
    await settle();

    expect(screen.getByText("Configuration active")).toBeInTheDocument();
    expect(screen.getByText("Identifiants locaux")).toBeInTheDocument();
    expect(screen.getByText("Synchronisation multi-organisateurs")).toBeInTheDocument();

    expect(screen.queryByText("Moteur pondéré")).toBeNull();
    expect(screen.queryByLabelText("Dock stream")).toBeNull();
    expect(screen.queryByLabelText("Ouvrir le Dock")).toBeNull();
  });

  it("switching back to Control Room restores the operational panels", async () => {
    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
    await settle();

    fireEvent.click(screen.getByLabelText("Administration"));
    await settle();

    fireEvent.click(screen.getByLabelText("Control Room"));
    await settle();

    expect(screen.getByText("Moteur pondéré")).toBeInTheDocument();
    expect(screen.queryByText("Configuration active")).toBeNull();
  });

  it("'Rejoindre un projet' from the Hub opens directly into Administration, where SyncPanel lives", async () => {
    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Rejoindre un projet"));
    await settle();

    await waitFor(() => {
      expect(screen.getByText("Synchronisation multi-organisateurs")).toBeInTheDocument();
    });
    expect(screen.queryByText("Moteur pondéré")).toBeNull();
  });
});
