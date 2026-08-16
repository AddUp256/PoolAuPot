import { describe, expect, it } from "vitest";
import {
  buildAutomationRunEffects,
  createAutomationRun,
  createAutomationDispatchBatch,
  decideAutomationRunStep,
  prepareAutomationDispatchPlan,
  prepareAutomationExecutionPlan,
  validateAutomationRules,
  type AutomationDispatchCapabilities,
  type AutomationCatalog,
  type AutomationRule
} from "./automation";

const catalog: AutomationCatalog = {
  obsScenes: ["Stream principal", "Intermission"],
  obsSourcesByScene: {
    "Stream principal": ["Camera", "Chat"],
    Intermission: ["Planning"]
  },
  mediaIds: ["ding"],
  variables: ["lastParticipant"],
  mediaEnabled: true,
  reducedMotion: false
};

const mockDispatchCapabilities: AutomationDispatchCapabilities = {
  obs: "mock",
  media: "mock",
  timer: "mock",
  variable: "mock"
};

describe("automation", () => {
  it("accepts valid OBS, media and variable actions", () => {
    const rules: AutomationRule[] = [
      {
        id: "chat-join",
        label: "Chat join",
        enabled: true,
        trigger: "participation.joined",
        actions: [
          { id: "set-name", kind: "variable.set", variableName: "lastParticipant", value: "{{participant}}" },
          { id: "show-chat", kind: "obs.source.show", sceneName: "Stream principal", sourceName: "Chat" },
          { id: "play-ding", kind: "media.play", mediaId: "ding", motion: "none" }
        ]
      }
    ];

    expect(validateAutomationRules(rules, catalog)).toMatchObject({
      errorCount: 0,
      warningCount: 0,
      validRuleCount: 1
    });
  });

  it("detects invalid OBS scenes, sources and variables", () => {
    const summary = validateAutomationRules(
      [
        {
          id: "broken",
          label: "Broken",
          enabled: true,
          trigger: "manual",
          actions: [
            { id: "scene", kind: "obs.scene.switch", sceneName: "Unknown" },
            { id: "source", kind: "obs.source.show", sceneName: "Intermission", sourceName: "Chat" },
            { id: "var", kind: "variable.set", variableName: "winner", value: "A" }
          ]
        }
      ],
      catalog
    );

    expect(summary.errorCount).toBe(3);
    expect(summary.issues.map((issue) => issue.code)).toEqual([
      "obs.scene.unknown",
      "obs.source.unknown",
      "variable.unknown"
    ]);
  });

  it("respects media-disabled and reduced-motion settings", () => {
    const summary = validateAutomationRules(
      [
        {
          id: "media",
          label: "Media",
          enabled: true,
          trigger: "draw.completed",
          actions: [{ id: "fanfare", kind: "media.play", mediaId: "ding", motion: "high" }]
        }
      ],
      { ...catalog, mediaEnabled: false, reducedMotion: true }
    );

    expect(summary.errorCount).toBe(1);
    expect(summary.warningCount).toBe(1);
    expect(summary.issues.map((issue) => issue.code)).toEqual(["media.disabled", "motion.reduced"]);
  });

  it("detects loops between automation rules", () => {
    const rules: AutomationRule[] = [
      {
        id: "a",
        label: "A",
        enabled: true,
        trigger: "manual",
        actions: [{ id: "run-b", kind: "automation.run", ruleId: "b" }]
      },
      {
        id: "b",
        label: "B",
        enabled: true,
        trigger: "manual",
        actions: [{ id: "run-a", kind: "automation.run", ruleId: "a" }]
      }
    ];

    const summary = validateAutomationRules(rules, catalog);

    expect(summary.errorCount).toBe(2);
    expect(summary.issues.map((issue) => issue.code)).toEqual(["automation.loop", "automation.loop"]);
  });

  it("prepares a semi-automatic execution plan for valid trigger rules", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "chat-join",
          label: "Chat join",
          enabled: true,
          trigger: "participation.joined",
          actions: [
            { id: "set-name", kind: "variable.set", variableName: "lastParticipant", value: "{{participant}}" },
            { id: "show-chat", kind: "obs.source.show", sceneName: "Stream principal", sourceName: "Chat" }
          ]
        }
      ],
      catalog,
      "participation.joined"
    );

    expect(plan.status).toBe("ready");
    expect(plan.steps).toHaveLength(2);
    expect(plan.steps.map((step) => step.requiresConfirmation)).toEqual([false, true]);
  });

  it("blocks execution plans when reachable rules have validation errors", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "draw",
          label: "Draw",
          enabled: true,
          trigger: "draw.completed",
          actions: [{ id: "scene", kind: "obs.scene.switch", sceneName: "Missing" }]
        }
      ],
      catalog,
      "draw.completed"
    );

    expect(plan.status).toBe("blocked");
    expect(plan.blockedRuleIds).toEqual(["draw"]);
    expect(plan.steps).toEqual([]);
  });

  it("reports no-rules when a trigger has no enabled rules", () => {
    const plan = prepareAutomationExecutionPlan([], catalog, "manual");

    expect(plan).toMatchObject({
      status: "no-rules",
      ruleCount: 0,
      steps: []
    });
  });

  it("expands enabled nested automation rules", () => {
    const rules: AutomationRule[] = [
      {
        id: "root",
        label: "Root",
        enabled: true,
        trigger: "manual",
        actions: [{ id: "run-child", kind: "automation.run", ruleId: "child" }]
      },
      {
        id: "child",
        label: "Child",
        enabled: true,
        trigger: "draw.completed",
        actions: [{ id: "wait", kind: "wait", durationMs: 500 }]
      }
    ];

    const plan = prepareAutomationExecutionPlan(rules, catalog, "manual");

    expect(plan.status).toBe("ready");
    expect(plan.steps).toHaveLength(1);
    expect(plan.steps[0]).toMatchObject({
      ruleId: "child",
      kind: "wait",
      detail: "500 ms"
    });
  });

  it("creates a mock run with automatic and pending steps", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "chat-join",
          label: "Chat join",
          enabled: true,
          trigger: "participation.joined",
          actions: [
            { id: "set-name", kind: "variable.set", variableName: "lastParticipant", value: "{{participant}}" },
            { id: "show-chat", kind: "obs.source.show", sceneName: "Stream principal", sourceName: "Chat" },
            { id: "play-ding", kind: "media.play", mediaId: "ding", motion: "none" }
          ]
        }
      ],
      catalog,
      "participation.joined"
    );

    const run = createAutomationRun(plan, "2026-08-16T08:00:00.000Z");

    expect(run.status).toBe("ready");
    expect(run.completedAt).toBeNull();
    expect(run.steps.map((step) => step.status)).toEqual(["automatic", "pending", "pending"]);
    expect(run.steps.map((step) => step.decidedAt)).toEqual([
      "2026-08-16T08:00:00.000Z",
      null,
      null
    ]);
  });

  it("confirms the last pending mock run step and completes the run", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "chat-join",
          label: "Chat join",
          enabled: true,
          trigger: "participation.joined",
          actions: [
            { id: "set-name", kind: "variable.set", variableName: "lastParticipant", value: "{{participant}}" },
            { id: "show-chat", kind: "obs.source.show", sceneName: "Stream principal", sourceName: "Chat" }
          ]
        }
      ],
      catalog,
      "participation.joined"
    );

    const run = createAutomationRun(plan, "2026-08-16T08:00:00.000Z");
    const nextRun = decideAutomationRunStep(
      run,
      "chat-join:show-chat",
      "confirm",
      "2026-08-16T08:00:03.000Z"
    );

    expect(nextRun.status).toBe("completed");
    expect(nextRun.completedAt).toBe("2026-08-16T08:00:03.000Z");
    expect(nextRun.steps.map((step) => step.status)).toEqual(["automatic", "confirmed"]);
  });

  it("can skip a pending mock run step", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "chat-join",
          label: "Chat join",
          enabled: true,
          trigger: "participation.joined",
          actions: [
            { id: "show-chat", kind: "obs.source.show", sceneName: "Stream principal", sourceName: "Chat" }
          ]
        }
      ],
      catalog,
      "participation.joined"
    );

    const run = createAutomationRun(plan, "2026-08-16T08:00:00.000Z");
    const nextRun = decideAutomationRunStep(
      run,
      "chat-join:show-chat",
      "skip",
      "2026-08-16T08:00:05.000Z"
    );

    expect(nextRun.status).toBe("completed");
    expect(nextRun.steps[0]).toMatchObject({
      status: "skipped",
      decidedAt: "2026-08-16T08:00:05.000Z"
    });
  });

  it("keeps blocked plans from creating executable mock steps", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "draw",
          label: "Draw",
          enabled: true,
          trigger: "draw.completed",
          actions: [{ id: "scene", kind: "obs.scene.switch", sceneName: "Missing" }]
        }
      ],
      catalog,
      "draw.completed"
    );

    const run = createAutomationRun(plan, "2026-08-16T08:00:00.000Z");

    expect(run.status).toBe("blocked");
    expect(run.blockedRuleIds).toEqual(["draw"]);
    expect(run.steps).toEqual([]);
    expect(decideAutomationRunStep(run, "draw:scene", "confirm")).toBe(run);
  });

  it("builds mock effects for automatic and confirmed run steps", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "chat-join",
          label: "Chat join",
          enabled: true,
          trigger: "participation.joined",
          actions: [
            { id: "set-name", kind: "variable.set", variableName: "lastParticipant", value: "{{participant}}" },
            { id: "wait", kind: "wait", durationMs: 500 },
            { id: "show-chat", kind: "obs.source.show", sceneName: "Stream principal", sourceName: "Chat" }
          ]
        }
      ],
      catalog,
      "participation.joined"
    );
    const run = createAutomationRun(plan, "2026-08-16T08:00:00.000Z");

    expect(buildAutomationRunEffects(run).map((effect) => effect.kind)).toEqual([
      "variable.set",
      "wait"
    ]);

    const nextRun = decideAutomationRunStep(
      run,
      "chat-join:show-chat",
      "confirm",
      "2026-08-16T08:00:02.000Z"
    );
    const effects = buildAutomationRunEffects(nextRun);

    expect(effects.map((effect) => effect.kind)).toEqual([
      "variable.set",
      "wait",
      "obs.source.show"
    ]);
    expect(effects[2]).toMatchObject({
      stepId: "chat-join:show-chat",
      emittedAt: "2026-08-16T08:00:02.000Z",
      status: "mocked",
      action: {
        kind: "obs.source.show",
        sceneName: "Stream principal",
        sourceName: "Chat"
      }
    });
  });

  it("does not create mock effects for skipped run steps", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "chat-join",
          label: "Chat join",
          enabled: true,
          trigger: "participation.joined",
          actions: [
            { id: "show-chat", kind: "obs.source.show", sceneName: "Stream principal", sourceName: "Chat" }
          ]
        }
      ],
      catalog,
      "participation.joined"
    );
    const run = createAutomationRun(plan, "2026-08-16T08:00:00.000Z");
    const nextRun = decideAutomationRunStep(
      run,
      "chat-join:show-chat",
      "skip",
      "2026-08-16T08:00:02.000Z"
    );

    expect(buildAutomationRunEffects(nextRun)).toEqual([]);
  });

  it("does not create mock effects for blocked runs", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "draw",
          label: "Draw",
          enabled: true,
          trigger: "draw.completed",
          actions: [{ id: "scene", kind: "obs.scene.switch", sceneName: "Missing" }]
        }
      ],
      catalog,
      "draw.completed"
    );

    expect(buildAutomationRunEffects(createAutomationRun(plan))).toEqual([]);
  });

  it("reports an empty dispatch plan without effects", () => {
    expect(prepareAutomationDispatchPlan([], mockDispatchCapabilities)).toMatchObject({
      status: "empty",
      itemCount: 0,
      readyCount: 0,
      blockedCount: 0,
      items: []
    });
  });

  it("prepares mock dispatch for available adapters", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "chat-join",
          label: "Chat join",
          enabled: true,
          trigger: "participation.joined",
          actions: [
            { id: "set-name", kind: "variable.set", variableName: "lastParticipant", value: "{{participant}}" },
            { id: "wait", kind: "wait", durationMs: 500 },
            { id: "show-chat", kind: "obs.source.show", sceneName: "Stream principal", sourceName: "Chat" },
            { id: "play-ding", kind: "media.play", mediaId: "ding", motion: "none" }
          ]
        }
      ],
      catalog,
      "participation.joined"
    );
    const run = createAutomationRun(plan, "2026-08-16T08:00:00.000Z");
    const withObs = decideAutomationRunStep(
      run,
      "chat-join:show-chat",
      "confirm",
      "2026-08-16T08:00:02.000Z"
    );
    const completed = decideAutomationRunStep(
      withObs,
      "chat-join:play-ding",
      "confirm",
      "2026-08-16T08:00:03.000Z"
    );
    const dispatchPlan = prepareAutomationDispatchPlan(
      buildAutomationRunEffects(completed),
      mockDispatchCapabilities
    );

    expect(dispatchPlan).toMatchObject({
      status: "ready",
      itemCount: 4,
      readyCount: 4,
      blockedCount: 0
    });
    expect(dispatchPlan.items.map((item) => item.adapter)).toEqual([
      "variable",
      "timer",
      "obs",
      "media"
    ]);
    expect(dispatchPlan.items.map((item) => item.mode)).toEqual(["mock", "mock", "mock", "mock"]);
  });

  it("blocks dispatch when the OBS adapter is unavailable", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "chat-join",
          label: "Chat join",
          enabled: true,
          trigger: "participation.joined",
          actions: [
            { id: "set-name", kind: "variable.set", variableName: "lastParticipant", value: "{{participant}}" },
            { id: "show-chat", kind: "obs.source.show", sceneName: "Stream principal", sourceName: "Chat" }
          ]
        }
      ],
      catalog,
      "participation.joined"
    );
    const run = createAutomationRun(plan, "2026-08-16T08:00:00.000Z");
    const completed = decideAutomationRunStep(
      run,
      "chat-join:show-chat",
      "confirm",
      "2026-08-16T08:00:02.000Z"
    );
    const dispatchPlan = prepareAutomationDispatchPlan(buildAutomationRunEffects(completed), {
      ...mockDispatchCapabilities,
      obs: "unavailable"
    });

    expect(dispatchPlan.status).toBe("blocked");
    expect(dispatchPlan.readyCount).toBe(1);
    expect(dispatchPlan.blockedCount).toBe(1);
    expect(dispatchPlan.items[1]).toMatchObject({
      adapter: "obs",
      status: "blocked",
      mode: null
    });
  });

  it("blocks media dispatch when media playback is unavailable", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "chat-join",
          label: "Chat join",
          enabled: true,
          trigger: "participation.joined",
          actions: [
            { id: "play-ding", kind: "media.play", mediaId: "ding", motion: "none" }
          ]
        }
      ],
      catalog,
      "participation.joined"
    );
    const run = createAutomationRun(plan, "2026-08-16T08:00:00.000Z");
    const completed = decideAutomationRunStep(
      run,
      "chat-join:play-ding",
      "confirm",
      "2026-08-16T08:00:02.000Z"
    );
    const dispatchPlan = prepareAutomationDispatchPlan(buildAutomationRunEffects(completed), {
      ...mockDispatchCapabilities,
      media: "unavailable"
    });

    expect(dispatchPlan).toMatchObject({
      status: "blocked",
      readyCount: 0,
      blockedCount: 1
    });
    expect(dispatchPlan.items[0]).toMatchObject({
      adapter: "media",
      status: "blocked"
    });
  });

  it("creates an empty mock dispatch batch without items", () => {
    const dispatchPlan = prepareAutomationDispatchPlan([], mockDispatchCapabilities);
    const batch = createAutomationDispatchBatch(dispatchPlan, "2026-08-16T08:00:00.000Z");

    expect(batch).toMatchObject({
      id: "dispatch-20260816T080000000Z",
      status: "empty",
      itemCount: 0,
      mockedCount: 0,
      blockedCount: 0,
      receipts: []
    });
  });

  it("records mock dispatch receipts for ready items", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "chat-join",
          label: "Chat join",
          enabled: true,
          trigger: "participation.joined",
          actions: [
            { id: "set-name", kind: "variable.set", variableName: "lastParticipant", value: "{{participant}}" },
            { id: "wait", kind: "wait", durationMs: 500 }
          ]
        }
      ],
      catalog,
      "participation.joined"
    );
    const run = createAutomationRun(plan, "2026-08-16T08:00:00.000Z");
    const dispatchPlan = prepareAutomationDispatchPlan(
      buildAutomationRunEffects(run),
      mockDispatchCapabilities
    );
    const batch = createAutomationDispatchBatch(dispatchPlan, "2026-08-16T08:00:04.000Z");

    expect(batch).toMatchObject({
      status: "completed",
      itemCount: 2,
      mockedCount: 2,
      blockedCount: 0
    });
    expect(batch.receipts.map((receipt) => receipt.status)).toEqual(["mocked", "mocked"]);
    expect(batch.receipts.map((receipt) => receipt.adapter)).toEqual(["variable", "timer"]);
    expect(batch.receipts[0]).toMatchObject({
      batchId: "dispatch-20260816T080004000Z",
      mode: "mock",
      dispatchedAt: "2026-08-16T08:00:04.000Z"
    });
  });

  it("records blocked receipts for unavailable adapters", () => {
    const plan = prepareAutomationExecutionPlan(
      [
        {
          id: "chat-join",
          label: "Chat join",
          enabled: true,
          trigger: "participation.joined",
          actions: [
            { id: "set-name", kind: "variable.set", variableName: "lastParticipant", value: "{{participant}}" },
            { id: "show-chat", kind: "obs.source.show", sceneName: "Stream principal", sourceName: "Chat" }
          ]
        }
      ],
      catalog,
      "participation.joined"
    );
    const run = createAutomationRun(plan, "2026-08-16T08:00:00.000Z");
    const completed = decideAutomationRunStep(
      run,
      "chat-join:show-chat",
      "confirm",
      "2026-08-16T08:00:02.000Z"
    );
    const dispatchPlan = prepareAutomationDispatchPlan(buildAutomationRunEffects(completed), {
      ...mockDispatchCapabilities,
      obs: "unavailable"
    });
    const batch = createAutomationDispatchBatch(dispatchPlan, "2026-08-16T08:00:04.000Z");

    expect(batch).toMatchObject({
      status: "blocked",
      itemCount: 2,
      mockedCount: 1,
      blockedCount: 1
    });
    expect(batch.receipts.map((receipt) => receipt.status)).toEqual(["mocked", "blocked"]);
    expect(batch.receipts[1]).toMatchObject({
      adapter: "obs",
      mode: null,
      message: "Dispatch blocked: OBS adapter is unavailable."
    });
  });
});
