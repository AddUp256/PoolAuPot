import type { AutomationCatalog } from "./automation";

export type ObsCatalogMode = "mock" | "live";

export type ObsCatalogHealthState = "mock" | "connected" | "stale" | "disconnected" | "error";

export interface ObsSceneCatalogEntry {
  name: string;
  sources: string[];
}

export interface ObsCatalogSnapshot {
  mode: ObsCatalogMode;
  fetchedAt: string;
  scenes: ObsSceneCatalogEntry[];
}

export interface ObsCatalogConnection {
  mode: ObsCatalogMode;
  connected: boolean;
  lastError: string | null;
}

export interface ObsCatalogHealth {
  state: ObsCatalogHealthState;
  mode: ObsCatalogMode;
  sceneCount: number;
  sourceCount: number;
  lastSyncedAt: string | null;
  canValidateScenes: boolean;
  stale: boolean;
}

const defaultObsCatalogStaleAfterMs = 5 * 60 * 1000;

export function mergeObsCatalogIntoAutomationCatalog(
  catalog: AutomationCatalog,
  snapshot: ObsCatalogSnapshot | null
): AutomationCatalog {
  if (!snapshot) {
    return catalog;
  }

  const obsScenes: string[] = [];
  const obsSourcesByScene: Record<string, string[]> = {};

  for (const scene of snapshot.scenes) {
    const sceneName = scene.name.trim();

    if (!sceneName) {
      continue;
    }

    if (!obsSourcesByScene[sceneName]) {
      obsScenes.push(sceneName);
      obsSourcesByScene[sceneName] = [];
    }

    const knownSources = new Set(obsSourcesByScene[sceneName]);

    for (const source of scene.sources) {
      const sourceName = source.trim();

      if (sourceName && !knownSources.has(sourceName)) {
        obsSourcesByScene[sceneName].push(sourceName);
        knownSources.add(sourceName);
      }
    }
  }

  return {
    ...catalog,
    obsScenes,
    obsSourcesByScene
  };
}

export function summarizeObsCatalogHealth(
  connection: ObsCatalogConnection,
  snapshot: ObsCatalogSnapshot | null,
  now = new Date().toISOString(),
  staleAfterMs = defaultObsCatalogStaleAfterMs
): ObsCatalogHealth {
  const sceneCount = snapshot?.scenes.length ?? 0;
  const sourceCount =
    snapshot?.scenes.reduce((total, scene) => total + scene.sources.length, 0) ?? 0;
  const stale = snapshot ? isObsCatalogStale(snapshot, now, staleAfterMs) : false;
  const base = {
    mode: connection.mode,
    sceneCount,
    sourceCount,
    lastSyncedAt: snapshot?.fetchedAt ?? null,
    canValidateScenes: Boolean(snapshot),
    stale
  };

  if (connection.lastError) {
    return {
      ...base,
      state: "error"
    };
  }

  if (!snapshot) {
    return {
      ...base,
      state: "disconnected"
    };
  }

  if (connection.mode === "mock" && connection.connected) {
    return {
      ...base,
      state: "mock"
    };
  }

  if (stale) {
    return {
      ...base,
      state: "stale"
    };
  }

  if (!connection.connected) {
    return {
      ...base,
      state: "disconnected"
    };
  }

  return {
    ...base,
    state: "connected"
  };
}

function isObsCatalogStale(
  snapshot: ObsCatalogSnapshot,
  now: string,
  staleAfterMs: number
): boolean {
  const fetchedAtMs = Date.parse(snapshot.fetchedAt);
  const nowMs = Date.parse(now);

  if (!Number.isFinite(fetchedAtMs) || !Number.isFinite(nowMs)) {
    return false;
  }

  return nowMs - fetchedAtMs > staleAfterMs;
}
