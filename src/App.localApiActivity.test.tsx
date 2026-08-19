import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { listenForLocalApiCommands } from "./infrastructure/localPersistence";

// UX-R11: the closest honest approximation of "conflict detected and
// proposed to the user" (mission §43) without a full distributed
// conflict-resolution protocol -- when the local HTTP API is used by an
// external tool, the Control Room shows it happened.

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
  invoke: vi.fn()
}));

let capturedCallback: ((event: { endpoint: string; payload: unknown }) => void) | null = null;

vi.mock("./infrastructure/localPersistence", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./infrastructure/localPersistence")>();
  return {
    ...actual,
    listenForLocalApiCommands: vi.fn(
      async (callback: (event: { endpoint: string; payload: unknown }) => void) => {
        capturedCallback = callback;
        return () => {};
      }
    )
  };
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

describe("Local API activity awareness (UX-R11)", () => {
  it("shows a strip when the local API receives a command, and clears on demand", async () => {
    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
    await settle();

    expect(vi.mocked(listenForLocalApiCommands)).toHaveBeenCalled();
    expect(screen.queryByLabelText("Activité de l'API locale")).toBeNull();

    await act(async () => {
      capturedCallback?.({ endpoint: "queue/open", payload: { projectId: "project_poolaupot" } });
    });

    const strip = screen.getByLabelText("Activité de l'API locale");
    expect(strip.textContent).toContain("queue/open");

    fireEvent.click(screen.getByText("Effacer"));
    expect(screen.queryByLabelText("Activité de l'API locale")).toBeNull();
  });
});
