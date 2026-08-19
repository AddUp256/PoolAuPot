import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";

// Requested after launch: sidebar links used to only scroll within one
// long page showing every Control Room panel at once. Clicking a specific
// panel's link now hides every other panel instead, and "Vue d'ensemble"
// (or the Dock icon) returns to the original all-panels view.

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
  invoke: vi.fn()
}));

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function openControlRoom() {
  render(<App />);
  await settle();

  fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
  await settle();
}

describe("Control Room single-panel focus", () => {
  it("shows every panel together by default", async () => {
    await openControlRoom();

    expect(screen.getByText("Moteur pondéré")).toBeInTheDocument();
    expect(screen.getByText("Résultats")).toBeInTheDocument();
    expect(screen.getByText("Classement")).toBeInTheDocument();
    expect(screen.getByText("Journal")).toBeInTheDocument();
  });

  it("focusing on Classement hides every other panel, with a way back", async () => {
    await openControlRoom();

    fireEvent.click(screen.getByLabelText("Classement"));
    await settle();

    expect(screen.queryByText("Moteur pondéré")).toBeNull();
    expect(screen.queryByText("Résultats")).toBeNull();
    expect(screen.queryByText("Journal")).toBeNull();
    expect(screen.getByText("Classement")).toBeInTheDocument();
    expect(screen.getByText("Vue focalisée : Classement")).toBeInTheDocument();

    fireEvent.click(screen.getByText(/Vue d'ensemble/));
    await settle();

    expect(screen.getByText("Moteur pondéré")).toBeInTheDocument();
    expect(screen.getByText("Journal")).toBeInTheDocument();
  });

  it("focusing on Audit shows only the activity journal", async () => {
    await openControlRoom();

    fireEvent.click(screen.getByLabelText("Audit"));
    await settle();

    expect(screen.getByText("Journal")).toBeInTheDocument();
    expect(screen.queryByText("Classement")).toBeNull();
    expect(screen.queryByText("Résultats")).toBeNull();

    fireEvent.click(screen.getByLabelText("Dock"));
    await settle();

    expect(screen.getByText("Journal")).toBeInTheDocument();
    expect(screen.getByText("Classement")).toBeInTheDocument();
  });
});
