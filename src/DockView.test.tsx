import { act, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { DockView } from "./DockView";

// UX-R7: real breakpoint-driven content, not a CSS reflow of the same
// elements -- see src/domain/dockLayout.ts (already covered directly by
// dockLayout.test.ts) and docs/ux-corrective-roadmap.md §4.2 for the four
// tiers this exercises through the actual mounted component.

function setInnerWidth(width: number) {
  Object.defineProperty(window, "innerWidth", { writable: true, configurable: true, value: width });
}

afterEach(() => {
  setInnerWidth(1280);
});

describe("DockView", () => {
  it("shows only the identity zone below 340px ('micro')", () => {
    setInnerWidth(320);
    render(<DockView />);

    const view = screen.getByLabelText("Stream Dock");
    expect(view.className).toContain("micro");
    expect(screen.getByText("PoolAuPot")).toBeInTheDocument();
    expect(screen.queryByText("en file")).toBeNull();
    expect(screen.queryByLabelText("Classement compact")).toBeNull();
  });

  it("adds the secondary counts block at 340px ('compact'), nothing more", () => {
    setInnerWidth(340);
    render(<DockView />);

    const view = screen.getByLabelText("Stream Dock");
    expect(view.className).toContain("compact");
    expect(screen.getByText("en file")).toBeInTheDocument();
    expect(screen.queryByLabelText("Classement compact")).toBeNull();
  });

  it("adds compact health at 420px ('standard')", () => {
    setInnerWidth(420);
    render(<DockView />);

    const view = screen.getByLabelText("Stream Dock");
    expect(view.className).toContain("standard");
    expect(screen.getByText("○ Prévisualisation")).toBeInTheDocument();
    expect(screen.queryByLabelText("Classement compact")).toBeNull();
  });

  it("adds the scrollable leaderboard zone at 500px ('full')", () => {
    setInnerWidth(500);
    render(<DockView />);

    const view = screen.getByLabelText("Stream Dock");
    expect(view.className).toContain("full");
    expect(screen.getByLabelText("Classement compact")).toBeInTheDocument();
  });

  it("re-renders with the new layout when the window is resized", () => {
    setInnerWidth(320);
    render(<DockView />);
    expect(screen.getByLabelText("Stream Dock").className).toContain("micro");

    act(() => {
      setInnerWidth(600);
      window.dispatchEvent(new Event("resize"));
    });

    expect(screen.getByLabelText("Stream Dock").className).toContain("full");
  });
});
