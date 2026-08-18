import { act, fireEvent, render } from "@testing-library/react";
import { axe } from "jest-axe";
import { describe, expect, it } from "vitest";
import { App } from "./App";

describe("App accessibility", () => {
  it("has no automatically detectable accessibility violations on the Project Hub", async () => {
    const { container, getByText } = render(<App />);

    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });

    // The Hub is what the app opens on now (see docs/ux-corrective-roadmap.md
    // UX-R2) -- confirm it actually rendered, not the operational screen,
    // so this check can't silently start covering the wrong thing.
    expect(getByText("PoolAuPot")).toBeInTheDocument();

    const results = await axe(container);
    expect(results).toHaveNoViolations();
  });

  it("has no automatically detectable accessibility violations on the operational screen behind the Hub", async () => {
    const { container, getByText } = render(<App />);

    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });

    // Any Hub action dismisses it, even in web-preview mode (the
    // underlying Tauri calls no-op, but the screen transition itself
    // doesn't depend on them succeeding) -- "Rejoindre un projet" is the
    // simplest one with no async work to await.
    fireEvent.click(getByText("Rejoindre un projet"));

    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });

    const results = await axe(container);
    expect(results).toHaveNoViolations();
  });
});
