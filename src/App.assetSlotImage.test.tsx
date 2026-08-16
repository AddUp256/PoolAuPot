import { render, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { AssetSlotImage } from "./App";

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
  invoke: vi.fn()
}));

vi.mock("./infrastructure/localPersistence", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./infrastructure/localPersistence")>();
  return {
    ...actual,
    isTauriRuntime: () => true,
    allowAssetFolder: vi.fn().mockResolvedValue(undefined),
    getProjectAssetLinks: vi.fn().mockResolvedValue({
      projectId: "project_poolaupot",
      links: [
        {
          slotId: "leaderboard.win",
          filePath: "C:/emotes/leaderboard.win.png",
          updatedAt: "2026-01-01T00:00:00.000Z"
        }
      ]
    })
  };
});

describe("AssetSlotImage", () => {
  it("renders the configured file for a linked slot once the mount effect resolves", async () => {
    const { container } = render(<AssetSlotImage slotId="leaderboard.win" alt="Victoire" />);

    const image = await waitFor(() => {
      const found = container.querySelector("img");
      if (!found) {
        throw new Error("image not rendered yet");
      }
      return found;
    });

    expect(image).toHaveAttribute(
      "src",
      "asset://localhost/C%3A%2Femotes%2Fleaderboard.win.png"
    );
  });

  it("renders nothing for a slot with no configured link", async () => {
    const { container } = render(<AssetSlotImage slotId="draw.result" alt="Résultat" />);

    await waitFor(() => {
      expect(container.querySelector("img")).toBeNull();
    });
  });
});
