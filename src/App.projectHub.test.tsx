import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ProjectHub } from "./App";

function sampleProject(overrides: Partial<Parameters<typeof ProjectHub>[0]["localProjects"][0]> = {}) {
  return {
    id: "project_poolaupot",
    name: "Championnat ouvert Yu-Gi-Oh! 2026",
    localState: "active",
    syncMode: "manual",
    updatedAt: "2026-08-19T10:00:00.000Z",
    seasonCount: 1,
    participantCount: 8,
    eventCount: 12,
    ...overrides
  };
}

describe("ProjectHub", () => {
  it("shows the empty state instead of a project list when there are no local projects", () => {
    render(
      <ProjectHub
        localProjects={[]}
        localExports={[]}
        onOpenProject={vi.fn()}
        onExploreDemo={vi.fn()}
        onImportExport={vi.fn()}
        onCreateProject={vi.fn()}
        onJoinProject={vi.fn()}
      />
    );

    expect(screen.getByText(/Aucun projet pour l'instant/)).toBeInTheDocument();
  });

  it("lists real local projects and opens the one the user clicks", () => {
    const onOpenProject = vi.fn();
    render(
      <ProjectHub
        localProjects={[sampleProject(), sampleProject({ id: "project_other", name: "Saison Été 2026" })]}
        localExports={[]}
        onOpenProject={onOpenProject}
        onExploreDemo={vi.fn()}
        onImportExport={vi.fn()}
        onCreateProject={vi.fn()}
        onJoinProject={vi.fn()}
      />
    );

    expect(screen.getByText("Championnat ouvert Yu-Gi-Oh! 2026")).toBeInTheDocument();
    expect(screen.getByText("Saison Été 2026")).toBeInTheDocument();

    const openButtons = screen.getAllByText("Ouvrir");
    fireEvent.click(openButtons[1]);

    expect(onOpenProject).toHaveBeenCalledWith("project_other");
    expect(onOpenProject).toHaveBeenCalledTimes(1);
  });

  it("never mentions SQLite, tokens, seeds or mocks -- this is the launch gate, not the dev cockpit", () => {
    render(
      <ProjectHub
        localProjects={[sampleProject()]}
        localExports={[]}
        onOpenProject={vi.fn()}
        onExploreDemo={vi.fn()}
        onImportExport={vi.fn()}
        onCreateProject={vi.fn()}
        onJoinProject={vi.fn()}
      />
    );

    const text = document.body.textContent ?? "";
    for (const forbidden of ["SQLite", "OBS", "token", "seed", "Mock", "mock"]) {
      expect(text).not.toContain(forbidden);
    }
  });

  it("calls onExploreDemo when the demo action is clicked", async () => {
    const onExploreDemo = vi.fn().mockResolvedValue(undefined);
    render(
      <ProjectHub
        localProjects={[]}
        localExports={[]}
        onOpenProject={vi.fn()}
        onExploreDemo={onExploreDemo}
        onImportExport={vi.fn()}
        onCreateProject={vi.fn()}
        onJoinProject={vi.fn()}
      />
    );

    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));

    await waitFor(() => {
      expect(onExploreDemo).toHaveBeenCalledTimes(1);
    });
  });

  it("calls onCreateProject (opens the real wizard) when 'Créer un projet' is clicked", () => {
    const onCreateProject = vi.fn();
    render(
      <ProjectHub
        localProjects={[]}
        localExports={[]}
        onOpenProject={vi.fn()}
        onExploreDemo={vi.fn()}
        onImportExport={vi.fn()}
        onCreateProject={onCreateProject}
        onJoinProject={vi.fn()}
      />
    );

    fireEvent.click(screen.getByText("Créer un projet"));
    expect(onCreateProject).toHaveBeenCalledTimes(1);
  });

  it("calls onJoinProject when 'Rejoindre un projet' is clicked", () => {
    const onJoinProject = vi.fn();
    render(
      <ProjectHub
        localProjects={[]}
        localExports={[]}
        onOpenProject={vi.fn()}
        onExploreDemo={vi.fn()}
        onImportExport={vi.fn()}
        onCreateProject={vi.fn()}
        onJoinProject={onJoinProject}
      />
    );

    fireEvent.click(screen.getByText("Rejoindre un projet"));
    expect(onJoinProject).toHaveBeenCalledTimes(1);
  });

  it("lists real local exports and imports the one the user clicks", async () => {
    const onImportExport = vi.fn().mockResolvedValue(undefined);
    render(
      <ProjectHub
        localProjects={[]}
        localExports={[
          { fileName: "PoolAuPot-2026-01-01.poolaupot.json", path: "C:/exports/x.json", bytes: 2048 }
        ]}
        onOpenProject={vi.fn()}
        onExploreDemo={vi.fn()}
        onImportExport={onImportExport}
        onCreateProject={vi.fn()}
        onJoinProject={vi.fn()}
      />
    );

    expect(screen.getByText("PoolAuPot-2026-01-01.poolaupot.json")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Importer" }));

    await waitFor(() => {
      expect(onImportExport).toHaveBeenCalledWith("PoolAuPot-2026-01-01.poolaupot.json");
    });
  });

  it("surfaces an error message when the demo action rejects, instead of failing silently", async () => {
    const onExploreDemo = vi.fn().mockRejectedValue(new Error("boom"));
    render(
      <ProjectHub
        localProjects={[]}
        localExports={[]}
        onOpenProject={vi.fn()}
        onExploreDemo={onExploreDemo}
        onImportExport={vi.fn()}
        onCreateProject={vi.fn()}
        onJoinProject={vi.fn()}
      />
    );

    fireEvent.click(screen.getByText("Explorer un projet de démonstration"));

    await waitFor(() => {
      expect(screen.getByText("boom")).toBeInTheDocument();
    });
  });
});
