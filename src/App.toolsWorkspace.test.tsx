import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "./App";

// UX-R9: DiagnosticsPanel moved out of Administration into its own
// "Outils" workspace -- a purely technical/support surface shouldn't
// sit next to day-to-day project configuration. See
// docs/ux-corrective-roadmap.md UX-R9.

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

describe("Outils workspace (UX-R9)", () => {
  it("shows the diagnostics tool only in Outils, not in Control Room or Administration", async () => {
    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
    await settle();

    // Control Room: absent.
    expect(screen.queryByText("Pack de diagnostics")).toBeNull();

    // Administration: absent (moved out).
    fireEvent.click(screen.getByLabelText("Administration"));
    await settle();
    expect(screen.queryByText("Pack de diagnostics")).toBeNull();

    // Outils: present, and nothing operational or config-related leaks in.
    fireEvent.click(screen.getByLabelText("Outils"));
    await settle();
    expect(screen.getByText("Pack de diagnostics")).toBeInTheDocument();
    expect(screen.queryByText("Moteur pondéré")).toBeNull();
    expect(screen.queryByText("Configuration active")).toBeNull();
  });
});
