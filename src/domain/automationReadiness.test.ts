import { describe, expect, it } from "vitest";
import {
  buildAutomationRunEffects,
  createAutomationDispatchBatch,
  createAutomationRun,
  decideAutomationRunStep,
  prepareAutomationDispatchPlan,
  prepareAutomationExecutionPlan,
  validateAutomationRules,
  type AutomationCatalog,
  type AutomationDispatchCapabilities,
  type AutomationRule
} from "./automation";
import { buildAutomationReadinessReport } from "./automationReadiness";
import type { ObsCatalogHealth } from "./obsCatalog";

const catalog: AutomationCatalog = {
  obsScenes: ["Stream principal"],
  obsSourcesByScene: {
    "Stream principal": ["Chat"]
  },
  mediaIds: ["ding"],
  variables: ["lastParticipant"],
  mediaEnabled: true,
  reducedMotion: false
};

const readyObsCatalogHealth: ObsCatalogHealth = {
  state: "mock",
  mode: "mock",
  sceneCount: 1,
  sourceCount: 1,
  lastSyncedAt: "2026-08-16T08:00:00.000Z",
  canValidateScenes: true,
  stale: false
};

const disconnectedObsCatalogHealth: ObsCatalogHealth = {
  state: "disconnected",
  mode: "mock",
  sceneCount: 0,
  sourceCount: 0,
  lastSyncedAt: null,
  canValidateScenes: false,
  stale: false
};

const mockDispatchCapabilities: AutomationDispatchCapabilities = {
  obs: "mock",
  media: "mock",
  timer: "mock",
  variable: "mock"
};

describe("automation readiness", () => {
  it("reports ready when validation, run, effects, preflight and receipts are complete", () => {
    const rules: AutomationRule[] = [
      {
        id: "join",
        label: "Join",
        enabled: true,
        trigger: "participation.joined",
        actions: [
          { id: "set-name", kind: "variable.set", variableName: "lastParticipant", value: "{{participant}}" },
          { id: "wait", kind: "wait", durationMs: 500 }
        ]
      }
    ];
    const validation = validateAutomationRules(rules, catalog);
    const executionPlan = prepareAutomationExecutionPlan(rules, catalog, "participation.joined");
    const run = createAutomationRun(executionPlan, "2026-08-16T08:00:00.000Z");
    const effects = buildAutomationRunEffects(run);
    const dispatchPlan = prepareAutomationDispatchPlan(effects, mockDispatchCapabilities);
    const dispatchBatch = createAutomationDispatchBatch(
      dispatchPlan,
      "2026-08-16T08:00:01.000Z"
    );

    const report = buildAutomationReadinessReport({
      validation,
      obsCatalogHealth: readyObsCatalogHealth,
      executionPlan,
      run,
      effectCount: effects.length,
      dispatchPlan,
      dispatchBatch
    });

    expect(report).toMatchObject({
      status: "ready",
      readyCount: 7,
      warningCount: 0,
      pendingCount: 0,
      blockedCount: 0
    });
  });

  it("reports attention while the mock run has not been armed", () => {
    const rules: AutomationRule[] = [
      {
        id: "join",
        label: "Join",
        enabled: true,
        trigger: "participation.joined",
        actions: [
          { id: "set-name", kind: "variable.set", variableName: "lastParticipant", value: "{{participant}}" }
        ]
      }
    ];
    const validation = validateAutomationRules(rules, catalog);
    const executionPlan = prepareAutomationExecutionPlan(rules, catalog, "participation.joined");
    const dispatchPlan = prepareAutomationDispatchPlan([], mockDispatchCapabilities);

    const report = buildAutomationReadinessReport({
      validation,
      obsCatalogHealth: disconnectedObsCatalogHealth,
      executionPlan,
      run: null,
      effectCount: 0,
      dispatchPlan,
      dispatchBatch: null
    });

    expect(report.status).toBe("attention");
    expect(report.pendingCount).toBe(5);
    expect(report.checks.map((check) => check.key)).toEqual([
      "validation",
      "obs.catalog",
      "execution.plan",
      "run",
      "effects",
      "dispatch.preflight",
      "dispatch.receipts"
    ]);
  });

  it("reports blocked when validation and execution plan contain errors", () => {
    const rules: AutomationRule[] = [
      {
        id: "broken",
        label: "Broken",
        enabled: true,
        trigger: "draw.completed",
        actions: [{ id: "scene", kind: "obs.scene.switch", sceneName: "Missing" }]
      }
    ];
    const validation = validateAutomationRules(rules, catalog);
    const executionPlan = prepareAutomationExecutionPlan(rules, catalog, "draw.completed");
    const dispatchPlan = prepareAutomationDispatchPlan([], mockDispatchCapabilities);

    const report = buildAutomationReadinessReport({
      validation,
      obsCatalogHealth: readyObsCatalogHealth,
      executionPlan,
      run: createAutomationRun(executionPlan, "2026-08-16T08:00:00.000Z"),
      effectCount: 0,
      dispatchPlan,
      dispatchBatch: null
    });

    expect(report.status).toBe("blocked");
    expect(report.blockedCount).toBe(3);
    expect(report.checks.filter((check) => check.status === "blocked").map((check) => check.key)).toEqual([
      "validation",
      "execution.plan",
      "run"
    ]);
  });

  it("reports blocked when dispatch and receipts contain unavailable adapters", () => {
    const rules: AutomationRule[] = [
      {
        id: "join",
        label: "Join",
        enabled: true,
        trigger: "participation.joined",
        actions: [{ id: "play", kind: "media.play", mediaId: "ding", motion: "none" }]
      }
    ];
    const validation = validateAutomationRules(rules, catalog);
    const executionPlan = prepareAutomationExecutionPlan(rules, catalog, "participation.joined");
    const run = decideAutomationRunStep(
      createAutomationRun(executionPlan, "2026-08-16T08:00:00.000Z"),
      "join:play",
      "confirm",
      "2026-08-16T08:00:01.000Z"
    );
    const effects = buildAutomationRunEffects(run);
    const dispatchPlan = prepareAutomationDispatchPlan(effects, {
      ...mockDispatchCapabilities,
      media: "unavailable"
    });
    const dispatchBatch = createAutomationDispatchBatch(
      dispatchPlan,
      "2026-08-16T08:00:02.000Z"
    );

    const report = buildAutomationReadinessReport({
      validation,
      obsCatalogHealth: readyObsCatalogHealth,
      executionPlan,
      run,
      effectCount: effects.length,
      dispatchPlan,
      dispatchBatch
    });

    expect(report.status).toBe("blocked");
    expect(report.blockedCount).toBe(2);
    expect(report.checks.filter((check) => check.status === "blocked").map((check) => check.key)).toEqual([
      "dispatch.preflight",
      "dispatch.receipts"
    ]);
  });
});
