import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DuelRuleCatalogPanel } from "./App";
import {
  createDuelRule,
  deleteDuelRule,
  listProjectDuelRules
} from "./infrastructure/localPersistence";

// Requested after launch: the organizer's own catalog of duel rule
// variants -- this app has no idea what game-specific rules a given
// tournament uses, so the catalog is entirely organizer-defined.

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
  invoke: vi.fn()
}));

vi.mock("./infrastructure/localPersistence", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./infrastructure/localPersistence")>();
  return {
    ...actual,
    isTauriRuntime: () => true,
    listProjectDuelRules: vi.fn(),
    createDuelRule: vi.fn(),
    deleteDuelRule: vi.fn()
  };
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

describe("DuelRuleCatalogPanel", () => {
  it("lists existing rules and creates a new one", async () => {
    vi.mocked(listProjectDuelRules)
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce([
        {
          id: "duel_rule_1",
          projectId: "project_1",
          name: "Best of 1",
          description: "Un seul jeu",
          createdAt: "2026-08-20T00:00:00.000Z",
          updatedAt: "2026-08-20T00:00:00.000Z"
        }
      ]);
    vi.mocked(createDuelRule).mockResolvedValue({
      id: "duel_rule_1",
      projectId: "project_1",
      name: "Best of 1",
      description: "Un seul jeu",
      createdAt: "2026-08-20T00:00:00.000Z",
      updatedAt: "2026-08-20T00:00:00.000Z"
    });

    render(<DuelRuleCatalogPanel projectId="project_1" />);
    await settle();

    fireEvent.change(screen.getByLabelText("Nom de la règle"), {
      target: { value: "Best of 1" }
    });
    fireEvent.change(screen.getByLabelText("Description (optionnelle)"), {
      target: { value: "Un seul jeu" }
    });
    fireEvent.click(screen.getByText("Ajouter la règle"));
    await settle();

    expect(vi.mocked(createDuelRule)).toHaveBeenCalledWith("project_1", "Best of 1", "Un seul jeu");
    expect(screen.getByText("Best of 1")).toBeInTheDocument();
  });

  it("deletes a rule", async () => {
    vi.mocked(listProjectDuelRules)
      .mockResolvedValueOnce([
        {
          id: "duel_rule_1",
          projectId: "project_1",
          name: "Best of 1",
          description: null,
          createdAt: "2026-08-20T00:00:00.000Z",
          updatedAt: "2026-08-20T00:00:00.000Z"
        }
      ])
      .mockResolvedValueOnce([]);
    vi.mocked(deleteDuelRule).mockResolvedValue(true);

    render(<DuelRuleCatalogPanel projectId="project_1" />);
    await settle();

    fireEvent.click(screen.getByLabelText("Supprimer la règle Best of 1"));
    await settle();

    expect(vi.mocked(deleteDuelRule)).toHaveBeenCalledWith("project_1", "duel_rule_1");
    expect(screen.getByText(/Aucune règle/)).toBeInTheDocument();
  });

  it("shows an empty-project note instead of a form when no project is active", async () => {
    render(<DuelRuleCatalogPanel projectId={null} />);
    await settle();

    expect(screen.getByText("Créez d'abord un projet local.")).toBeInTheDocument();
    expect(screen.queryByLabelText("Nom de la règle")).toBeNull();
  });
});
