import { describe, expect, it } from "vitest";
import type { AutomationReadinessReport } from "./automationReadiness";
import type { ChatIntegrationHealth } from "./chatIntegrations";
import type { DrawPreview } from "./drawEngine";
import type { LeaderboardRow } from "./leaderboard";
import {
  buildProjectReadinessReport,
  type ProjectReadinessPersistence
} from "./projectReadiness";

const readyPersistence: ProjectReadinessPersistence = {
  available: true,
  mode: "tauri-sqlite",
  schemaVersion: 1,
  latestSchemaVersion: 1,
  projectCount: 1,
  eventCount: 12
};

const readyChat: ChatIntegrationHealth[] = [
  {
    platform: "twitch",
    mode: "mock",
    state: "mock",
    connected: false,
    requiredPermissions: ["chat:read"],
    grantedPermissions: [],
    missingPermissions: ["chat:read"],
    canReadMessages: true
  }
];

const readyDrawPreview: DrawPreview = {
  eligibleCount: 2,
  excludedCount: 1,
  candidates: []
};

const readyLeaderboard: LeaderboardRow[] = [
  {
    participantId: "p1",
    displayName: "Alice",
    played: 1,
    wins: 1,
    draws: 0,
    losses: 0,
    points: 3,
    winRate: 1
  }
];

const readyAutomation: AutomationReadinessReport = {
  status: "ready",
  readyCount: 7,
  warningCount: 0,
  pendingCount: 0,
  blockedCount: 0,
  checks: []
};

describe("project readiness", () => {
  it("reports ready when every pre-live area is ready", () => {
    const report = buildProjectReadinessReport({
      persistence: readyPersistence,
      chatIntegrations: readyChat,
      drawPreview: readyDrawPreview,
      selectedDrawCount: 1,
      leaderboardRows: readyLeaderboard,
      completedMatchCount: 1,
      automation: readyAutomation
    });

    expect(report).toMatchObject({
      status: "ready",
      readyCount: 5,
      warningCount: 0,
      pendingCount: 0,
      blockedCount: 0
    });
  });

  it("reports attention for preview or incomplete live preparation", () => {
    const report = buildProjectReadinessReport({
      persistence: {
        ...readyPersistence,
        mode: "web-preview"
      },
      chatIntegrations: [],
      drawPreview: readyDrawPreview,
      selectedDrawCount: 1,
      leaderboardRows: readyLeaderboard,
      completedMatchCount: 0,
      automation: {
        ...readyAutomation,
        status: "attention",
        readyCount: 3,
        warningCount: 1,
        pendingCount: 3
      }
    });

    expect(report.status).toBe("attention");
    expect(report.warningCount).toBe(3);
    expect(report.pendingCount).toBe(1);
    expect(report.blockedCount).toBe(0);
    expect(report.checks.map((check) => check.key)).toEqual([
      "persistence",
      "chat.sources",
      "draw",
      "leaderboard",
      "automation"
    ]);
  });

  it("reports blocked when critical local-live checks fail", () => {
    const report = buildProjectReadinessReport({
      persistence: {
        ...readyPersistence,
        available: false,
        error: "database locked"
      },
      chatIntegrations: [
        {
          ...readyChat[0],
          mode: "live",
          state: "disconnected",
          canReadMessages: false
        }
      ],
      drawPreview: {
        eligibleCount: 1,
        excludedCount: 3,
        candidates: []
      },
      selectedDrawCount: 2,
      leaderboardRows: [],
      completedMatchCount: 0,
      automation: {
        ...readyAutomation,
        status: "blocked",
        readyCount: 2,
        blockedCount: 2
      }
    });

    expect(report.status).toBe("blocked");
    expect(report.blockedCount).toBe(5);
    expect(report.checks.filter((check) => check.status === "blocked").map((check) => check.key)).toEqual([
      "persistence",
      "chat.sources",
      "draw",
      "leaderboard",
      "automation"
    ]);
  });

  it("warns when only part of the enabled chat sources can read messages", () => {
    const report = buildProjectReadinessReport({
      persistence: readyPersistence,
      chatIntegrations: [
        readyChat[0],
        {
          platform: "youtube",
          mode: "live",
          state: "permission-missing",
          connected: true,
          requiredPermissions: ["youtube.liveChatMessages.readonly"],
          grantedPermissions: [],
          missingPermissions: ["youtube.liveChatMessages.readonly"],
          canReadMessages: false
        }
      ],
      drawPreview: readyDrawPreview,
      selectedDrawCount: 1,
      leaderboardRows: readyLeaderboard,
      completedMatchCount: 1,
      automation: readyAutomation
    });

    expect(report.status).toBe("attention");
    expect(report.checks.find((check) => check.key === "chat.sources")).toMatchObject({
      status: "warning",
      message: "1/2 source(s) lisible(s)"
    });
  });
});
