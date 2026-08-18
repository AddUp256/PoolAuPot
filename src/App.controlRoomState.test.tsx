import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "./App";

// UX-R6: the Control Room's state banner is wired to the same handlers
// as the existing Dock buttons -- these tests exercise it through the
// full App, not just the pure domain function (already covered by
// src/domain/controlRoomState.test.ts), to prove the wiring itself
// works end to end.

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

describe("Control Room state banner (UX-R6)", () => {
  it("shows 'Participation ouverte' with a 'Fermer' action on the freshly seeded demo project, and clicking it flips the Dock state too", async () => {
    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
    await settle();

    const banner = screen.getByLabelText("État de la session");
    expect(within(banner).getByText("Participation ouverte")).toBeInTheDocument();
    const primaryButton = within(banner).getByRole("button", { name: "Fermer la participation" });

    // The Dock's own toggle should agree with the banner before any click.
    expect(screen.getByLabelText("Fermer la participation")).toBeInTheDocument();

    fireEvent.click(primaryButton);

    // Clicking the banner's action closes participation -- the Dock's
    // toggle should now read the opposite state, proving both surfaces
    // share the same underlying isParticipationOpen state.
    expect(screen.getByLabelText("Ouvrir la participation")).toBeInTheDocument();
  });

  it("does not appear in the Administration space", async () => {
    render(<App />);
    await settle();

    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));
    await settle();

    fireEvent.click(screen.getByLabelText("Administration"));
    await settle();

    expect(screen.queryByLabelText("État de la session")).toBeNull();
  });
});
