import type { AutomationReadinessReport } from "./automationReadiness";
import type { ChatIntegrationHealth } from "./chatIntegrations";
import type { DrawPreview } from "./drawEngine";
import type { LeaderboardRow } from "./leaderboard";

export type ProjectReadinessStatus = "ready" | "attention" | "blocked";

export type ProjectReadinessCheckStatus = "ready" | "warning" | "pending" | "blocked";

export type ProjectReadinessCheckKey =
  | "persistence"
  | "chat.sources"
  | "draw"
  | "leaderboard"
  | "automation";

export interface ProjectReadinessPersistence {
  available: boolean;
  mode: "checking" | "tauri-sqlite" | "web-preview";
  schemaVersion: number;
  latestSchemaVersion: number;
  projectCount: number;
  eventCount: number;
  error?: string;
}

export interface ProjectReadinessCheck {
  key: ProjectReadinessCheckKey;
  label: string;
  status: ProjectReadinessCheckStatus;
  message: string;
}

export interface ProjectReadinessReport {
  status: ProjectReadinessStatus;
  readyCount: number;
  warningCount: number;
  pendingCount: number;
  blockedCount: number;
  checks: ProjectReadinessCheck[];
}

export interface ProjectReadinessInput {
  persistence: ProjectReadinessPersistence;
  chatIntegrations: ChatIntegrationHealth[];
  drawPreview: DrawPreview;
  selectedDrawCount: number;
  leaderboardRows: LeaderboardRow[];
  completedMatchCount: number;
  automation: AutomationReadinessReport;
}

export function buildProjectReadinessReport(
  input: ProjectReadinessInput
): ProjectReadinessReport {
  const checks: ProjectReadinessCheck[] = [
    persistenceReadinessCheck(input.persistence),
    chatReadinessCheck(input.chatIntegrations),
    drawReadinessCheck(input.drawPreview, input.selectedDrawCount),
    leaderboardReadinessCheck(input.leaderboardRows, input.completedMatchCount),
    automationReadinessCheck(input.automation)
  ];
  const blockedCount = checks.filter((check) => check.status === "blocked").length;
  const warningCount = checks.filter((check) => check.status === "warning").length;
  const pendingCount = checks.filter((check) => check.status === "pending").length;
  const readyCount = checks.filter((check) => check.status === "ready").length;

  return {
    status: blockedCount > 0 ? "blocked" : warningCount + pendingCount > 0 ? "attention" : "ready",
    readyCount,
    warningCount,
    pendingCount,
    blockedCount,
    checks
  };
}

function persistenceReadinessCheck(
  persistence: ProjectReadinessPersistence
): ProjectReadinessCheck {
  if (persistence.mode === "checking") {
    return {
      key: "persistence",
      label: "Persistance",
      status: "pending",
      message: "SQLite en vérification"
    };
  }

  if (!persistence.available || persistence.error) {
    return {
      key: "persistence",
      label: "Persistance",
      status: "blocked",
      message: persistence.error ?? "SQLite indisponible"
    };
  }

  if (persistence.projectCount === 0) {
    return {
      key: "persistence",
      label: "Persistance",
      status: "blocked",
      message: "Aucun projet local"
    };
  }

  if (persistence.schemaVersion < persistence.latestSchemaVersion) {
    return {
      key: "persistence",
      label: "Persistance",
      status: "warning",
      message: `SQLite v${persistence.schemaVersion}, v${persistence.latestSchemaVersion} attendue`
    };
  }

  if (persistence.mode === "web-preview") {
    return {
      key: "persistence",
      label: "Persistance",
      status: "warning",
      message: "Mode prévisualisation web"
    };
  }

  return {
    key: "persistence",
    label: "Persistance",
    status: "ready",
    message: `SQLite v${persistence.schemaVersion} · ${persistence.projectCount} projet(s)`
  };
}

function chatReadinessCheck(integrations: ChatIntegrationHealth[]): ProjectReadinessCheck {
  const enabledIntegrations = integrations.filter((integration) => integration.state !== "disabled");

  if (enabledIntegrations.length === 0) {
    return {
      key: "chat.sources",
      label: "Sources chat",
      status: "pending",
      message: "Aucune source chat active"
    };
  }

  const readableIntegrations = enabledIntegrations.filter((integration) => integration.canReadMessages);

  if (readableIntegrations.length === 0) {
    return {
      key: "chat.sources",
      label: "Sources chat",
      status: "blocked",
      message: "Aucune source chat lisible"
    };
  }

  if (readableIntegrations.length < enabledIntegrations.length) {
    return {
      key: "chat.sources",
      label: "Sources chat",
      status: "warning",
      message: `${readableIntegrations.length}/${enabledIntegrations.length} source(s) lisible(s)`
    };
  }

  return {
    key: "chat.sources",
    label: "Sources chat",
    status: "ready",
    message: `${readableIntegrations.length} source(s) lisible(s)`
  };
}

function drawReadinessCheck(
  preview: DrawPreview,
  selectedDrawCount: number
): ProjectReadinessCheck {
  if (!Number.isFinite(selectedDrawCount) || selectedDrawCount <= 0) {
    return {
      key: "draw",
      label: "Tirage",
      status: "blocked",
      message: "Nombre de tirés invalide"
    };
  }

  if (preview.eligibleCount === 0) {
    return {
      key: "draw",
      label: "Tirage",
      status: "blocked",
      message: "Aucun participant éligible"
    };
  }

  if (preview.eligibleCount < selectedDrawCount) {
    return {
      key: "draw",
      label: "Tirage",
      status: "blocked",
      message: `${preview.eligibleCount}/${selectedDrawCount} participant(s) éligible(s)`
    };
  }

  return {
    key: "draw",
    label: "Tirage",
    status: "ready",
    message: `${preview.eligibleCount} éligible(s), ${preview.excludedCount} exclu(s)`
  };
}

function leaderboardReadinessCheck(
  rows: LeaderboardRow[],
  completedMatchCount: number
): ProjectReadinessCheck {
  if (rows.length === 0) {
    return {
      key: "leaderboard",
      label: "Leaderboard",
      status: "blocked",
      message: "Aucun participant classable"
    };
  }

  if (completedMatchCount === 0) {
    return {
      key: "leaderboard",
      label: "Leaderboard",
      status: "warning",
      message: `${rows.length} participant(s), aucun match terminé`
    };
  }

  return {
    key: "leaderboard",
    label: "Leaderboard",
    status: "ready",
    message: `${rows.length} participant(s), ${completedMatchCount} match(s)`
  };
}

function automationReadinessCheck(
  automation: AutomationReadinessReport
): ProjectReadinessCheck {
  if (automation.status === "blocked") {
    return {
      key: "automation",
      label: "Automation",
      status: "blocked",
      message: `${automation.blockedCount} blocage(s) automation`
    };
  }

  if (automation.status === "attention") {
    return {
      key: "automation",
      label: "Automation",
      status: "warning",
      message: `${automation.readyCount}/${automation.checks.length} contrôle(s) OK`
    };
  }

  return {
    key: "automation",
    label: "Automation",
    status: "ready",
    message: `${automation.readyCount} contrôle(s) OK`
  };
}
