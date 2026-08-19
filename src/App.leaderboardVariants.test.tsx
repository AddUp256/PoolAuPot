import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "./App";

// UX-R8: admin/live are two views of the same full stat columns (rank,
// name, played, wins, draws, losses, win rate, points) -- the Dock's own
// leaderboard (DockView.tsx, covered by DockView.test.tsx) is the
// genuinely reduced "compact" variant, and PublicViewPanel already
// covers "public". This file proves the desktop panel's column count is
// real (not shrunk-font padding) and that the admin/live toggle actually
// hides/shows the tie-breaker controls.

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

describe("Leaderboard admin/live variants (UX-R8)", () => {
  it("shows the full 8-column header and tie-breaker controls by default (admin)", async () => {
    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
    await settle();

    const header = document.querySelector(".leaderboard-list-header");
    expect(header).not.toBeNull();
    // rank, name, played, wins, draws, losses, win rate, points --
    // strictly more than the Dock's compact 2 columns (name + points).
    expect(header?.children.length).toBe(8);

    expect(screen.getByLabelText("Critère classement 1")).toBeInTheDocument();
  });

  it("hides the tie-breaker controls in 'Live' without changing the column count", async () => {
    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
    await settle();

    fireEvent.click(screen.getByRole("tab", { name: "Live" }));
    await settle();

    expect(screen.queryByLabelText("Critère classement 1")).toBeNull();
    expect(document.querySelector(".leaderboard-list-header")?.children.length).toBe(8);
  });

  it("switching back to 'Admin' restores the tie-breaker controls", async () => {
    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
    await settle();

    fireEvent.click(screen.getByRole("tab", { name: "Live" }));
    await settle();
    fireEvent.click(screen.getByRole("tab", { name: "Admin" }));
    await settle();

    expect(screen.getByLabelText("Critère classement 1")).toBeInTheDocument();
  });

  it("the desktop view's 8 columns are real markup, not a shrunk-font illusion -- the Dock's own leaderboard (DockView.test.tsx) renders only 2", async () => {
    render(<App />);
    await settle();
    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
    await settle();

    const header = document.querySelector(".leaderboard-list-header");
    expect(header?.children.length).toBe(8);
    for (const child of Array.from(header?.children ?? [])) {
      expect(getComputedStyle(child).display).not.toBe("none");
    }
  });
});
