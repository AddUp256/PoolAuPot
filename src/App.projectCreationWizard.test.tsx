import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ProjectCreationWizard } from "./App";
import {
  createProject,
  updateProjectFeatureManifest,
  updateProjectNormalizationSettings
} from "./infrastructure/localPersistence";

vi.mock("./infrastructure/localPersistence", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./infrastructure/localPersistence")>();
  return {
    ...actual,
    isTauriRuntime: () => true,
    createProject: vi.fn().mockResolvedValue({
      projectId: "project_new",
      projectName: "Test",
      seasonId: "season_new",
      eventId: "event_new"
    }),
    updateProjectFeatureManifest: vi.fn().mockResolvedValue({
      status: "updated",
      manifest: {},
      eventId: "event_manifest"
    }),
    updateProjectNormalizationSettings: vi.fn().mockResolvedValue({
      status: "updated",
      settings: {},
      conflicts: [],
      eventId: "event_normalization"
    })
  };
});

function goToStep(targetLabel: string) {
  // Click "Suivant" until the target step's heading is visible -- caps the
  // loop instead of looping forever if a step is unexpectedly missing.
  // Fills in the required project name on the way through, since the
  // identity step deliberately blocks "Suivant" until one is entered.
  for (let attempt = 0; attempt < 8; attempt += 1) {
    if (screen.queryByRole("region", { name: targetLabel })) {
      return;
    }
    const nameField = screen.queryByLabelText("Nom du projet") as HTMLInputElement | null;
    if (nameField && nameField.value.trim().length === 0) {
      fireEvent.change(nameField, { target: { value: "Projet de test" } });
    }
    fireEvent.click(screen.getByText("Suivant"));
  }
  throw new Error(`step "${targetLabel}" was never reached`);
}

describe("ProjectCreationWizard", () => {
  it("hides the chat step entirely when no chat registration method is selected", () => {
    render(<ProjectCreationWizard onCancel={vi.fn()} onProjectCreated={vi.fn()} />);

    // usage -> identity
    fireEvent.click(screen.getByText("Suivant"));
    fireEvent.change(screen.getByLabelText("Nom du projet"), {
      target: { value: "Test" }
    });
    // identity -> registration (manual/csv only, twitch/youtube left unchecked)
    fireEvent.click(screen.getByText("Suivant"));
    // registration -> should skip straight to normalization, not chat
    fireEvent.click(screen.getByText("Suivant"));

    expect(screen.queryByRole("region", { name: "Étape : Commandes chat" })).toBeNull();
    expect(screen.getByRole("region", { name: "Étape : Normalisation des pseudos" })).toBeInTheDocument();
  });

  it("shows the chat step once Twitch or YouTube registration is selected", () => {
    render(<ProjectCreationWizard onCancel={vi.fn()} onProjectCreated={vi.fn()} />);

    fireEvent.click(screen.getByText("Suivant"));
    fireEvent.change(screen.getByLabelText("Nom du projet"), {
      target: { value: "Test" }
    });
    fireEvent.click(screen.getByText("Suivant"));
    fireEvent.click(screen.getByText("Twitch"));
    fireEvent.click(screen.getByText("Suivant"));

    expect(screen.getByRole("region", { name: "Étape : Commandes chat" })).toBeInTheDocument();
    expect(screen.getByText("!inscription [PseudoInGame]")).toBeInTheDocument();
  });

  it("labels every non-functional draw system as 'Bientôt disponible' and never presents it as active", () => {
    render(<ProjectCreationWizard onCancel={vi.fn()} onProjectCreated={vi.fn()} />);
    goToStep("Étape : Systèmes de tirage");

    expect(screen.getAllByText(/Bientôt disponible/).length).toBe(10);
    // The two implemented systems must NOT carry the label.
    const weightedRow = screen.getByText("Tirage pondéré").closest("label");
    expect(weightedRow?.textContent).not.toContain("Bientôt disponible");
  });

  it("gives each draw system its own hover description and example, not just a name", () => {
    render(<ProjectCreationWizard onCancel={vi.fn()} onProjectCreated={vi.fn()} />);
    goToStep("Étape : Systèmes de tirage");

    const bracketRow = screen.getByText("Bracket").closest("label") as HTMLElement;
    expect(
      within(bracketRow).getByText(/Élimination directe organisée en arbre/)
    ).toBeInTheDocument();
    expect(within(bracketRow).getByText(/Ex\. :/)).toBeInTheDocument();

    const weightedRow = screen.getByText("Tirage pondéré").closest("label") as HTMLElement;
    expect(
      within(weightedRow).getByText(/Tire aléatoirement des participants dans la file/)
    ).toBeInTheDocument();

    // Every option gets its own tooltip, not a single shared one.
    expect(screen.getAllByRole("tooltip", { hidden: true }).length).toBe(12);
  });

  it("applying the 'Championnat ouvert' preset matches the Yu-Gi-Oh! use case from the brief", () => {
    render(<ProjectCreationWizard onCancel={vi.fn()} onProjectCreated={vi.fn()} />);

    fireEvent.click(screen.getByText("Championnat ouvert"));
    fireEvent.click(screen.getByText("Suivant"));
    fireEvent.change(screen.getByLabelText("Nom du projet"), {
      target: { value: "Championnat ouvert Yu-Gi-Oh! 2026" }
    });
    fireEvent.click(screen.getByText("Suivant"));

    // Registration step should already have all four methods checked from
    // the preset, matching the brief's Yu-Gi-Oh! description.
    for (const label of ["Manuellement par l'organisation", "Import CSV", "Twitch", "YouTube"]) {
      const checkbox = screen.getByText(label).closest("label")?.querySelector("input");
      expect(checkbox).toBeChecked();
    }
  });

  it("cancels without creating anything", () => {
    const onCancel = vi.fn();
    render(<ProjectCreationWizard onCancel={onCancel} onProjectCreated={vi.fn()} />);

    fireEvent.click(screen.getByText("Annuler"));

    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(createProject).not.toHaveBeenCalled();
  });

  it("creates the project, writes the feature manifest and normalization settings, then reports the new project id", async () => {
    const onProjectCreated = vi.fn();
    render(<ProjectCreationWizard onCancel={vi.fn()} onProjectCreated={onProjectCreated} />);

    fireEvent.click(screen.getByText("Suivant"));
    fireEvent.change(screen.getByLabelText("Nom du projet"), {
      target: { value: "Championnat printemps" }
    });
    goToStep("Étape : Résumé");

    fireEvent.click(screen.getByText("Créer le projet"));

    await waitFor(() => {
      expect(onProjectCreated).toHaveBeenCalledWith("project_new");
    });

    expect(createProject).toHaveBeenCalledWith("Championnat printemps", "Saison 1");
    expect(updateProjectFeatureManifest).toHaveBeenCalledTimes(1);
    expect(updateProjectFeatureManifest).toHaveBeenCalledWith(
      "project_new",
      expect.objectContaining({ schemaVersion: 1, configuredAt: null })
    );
    expect(updateProjectNormalizationSettings).toHaveBeenCalledTimes(1);
  });

  it("blocks leaving the identity step (and reaching Résumé) until a project name is entered", () => {
    render(<ProjectCreationWizard onCancel={vi.fn()} onProjectCreated={vi.fn()} />);

    fireEvent.click(screen.getByText("Suivant")); // usage -> identity
    expect(screen.getByRole("region", { name: "Étape : Nom du projet" })).toBeInTheDocument();

    fireEvent.click(screen.getByText("Suivant")); // blocked: name still empty
    expect(screen.getByRole("region", { name: "Étape : Nom du projet" })).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText("Nom du projet"), {
      target: { value: "Une ligue" }
    });
    fireEvent.click(screen.getByText("Suivant"));
    expect(screen.getByRole("region", { name: "Étape : Inscriptions" })).toBeInTheDocument();
  });
});
