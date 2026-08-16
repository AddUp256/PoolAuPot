import { describe, expect, it } from "vitest";
import type { AutomationCatalog } from "./automation";
import {
  mergeObsCatalogIntoAutomationCatalog,
  summarizeObsCatalogHealth,
  type ObsCatalogConnection,
  type ObsCatalogSnapshot
} from "./obsCatalog";

const baseCatalog: AutomationCatalog = {
  obsScenes: ["Seed"],
  obsSourcesByScene: {
    Seed: ["Old source"]
  },
  mediaIds: ["ding"],
  variables: ["lastParticipant"],
  mediaEnabled: true,
  reducedMotion: false
};

const liveConnection: ObsCatalogConnection = {
  mode: "live",
  connected: true,
  lastError: null
};

const snapshot: ObsCatalogSnapshot = {
  mode: "mock",
  fetchedAt: "2026-08-16T10:00:00.000Z",
  scenes: [
    {
      name: "Stream principal",
      sources: ["Camera", "Chat"]
    },
    {
      name: "Stream principal",
      sources: ["Chat", "Overlay tirage"]
    },
    {
      name: "Tirage live",
      sources: ["Overlay tirage"]
    }
  ]
};

describe("obs catalog", () => {
  it("keeps the automation catalog unchanged without an OBS snapshot", () => {
    expect(mergeObsCatalogIntoAutomationCatalog(baseCatalog, null)).toBe(baseCatalog);
  });

  it("hydrates automation OBS scenes and sources from a snapshot", () => {
    const catalog = mergeObsCatalogIntoAutomationCatalog(baseCatalog, snapshot);

    expect(catalog.obsScenes).toEqual(["Stream principal", "Tirage live"]);
    expect(catalog.obsSourcesByScene).toEqual({
      "Stream principal": ["Camera", "Chat", "Overlay tirage"],
      "Tirage live": ["Overlay tirage"]
    });
    expect(catalog.mediaIds).toEqual(baseCatalog.mediaIds);
  });

  it("reports a disconnected catalog before the first sync", () => {
    const health = summarizeObsCatalogHealth(
      { mode: "mock", connected: false, lastError: null },
      null,
      "2026-08-16T10:01:00.000Z"
    );

    expect(health).toMatchObject({
      state: "disconnected",
      sceneCount: 0,
      sourceCount: 0,
      canValidateScenes: false
    });
  });

  it("reports a synced mock catalog", () => {
    const health = summarizeObsCatalogHealth(
      { mode: "mock", connected: true, lastError: null },
      snapshot,
      "2026-08-16T10:01:00.000Z"
    );

    expect(health).toMatchObject({
      state: "mock",
      sceneCount: 3,
      sourceCount: 5,
      canValidateScenes: true,
      stale: false
    });
  });

  it("marks a live catalog as stale after the freshness window", () => {
    const health = summarizeObsCatalogHealth(
      liveConnection,
      snapshot,
      "2026-08-16T10:10:01.000Z",
      10 * 60 * 1000
    );

    expect(health).toMatchObject({
      state: "stale",
      canValidateScenes: true,
      stale: true
    });
  });

  it("reports errors while keeping a cached catalog usable for validation", () => {
    const health = summarizeObsCatalogHealth(
      { mode: "live", connected: false, lastError: "OBS WebSocket refused connection" },
      snapshot,
      "2026-08-16T10:01:00.000Z"
    );

    expect(health).toMatchObject({
      state: "error",
      canValidateScenes: true,
      lastSyncedAt: "2026-08-16T10:00:00.000Z"
    });
  });
});
