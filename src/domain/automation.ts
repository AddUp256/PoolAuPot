export type AutomationTrigger =
  | "manual"
  | "participation.joined"
  | "draw.completed"
  | "match.result.recorded";

export type AutomationAction =
  | {
      id: string;
      kind: "obs.scene.switch";
      sceneName: string;
    }
  | {
      id: string;
      kind: "obs.source.show";
      sceneName: string;
      sourceName: string;
    }
  | {
      id: string;
      kind: "media.play";
      mediaId: string;
      motion: "none" | "subtle" | "high";
    }
  | {
      id: string;
      kind: "wait";
      durationMs: number;
    }
  | {
      id: string;
      kind: "variable.set";
      variableName: string;
      value: string;
    }
  | {
      id: string;
      kind: "automation.run";
      ruleId: string;
    };

export type AutomationExecutableAction = Exclude<AutomationAction, { kind: "automation.run" }>;

export type AutomationExecutableActionKind = AutomationExecutableAction["kind"];

export interface AutomationRule {
  id: string;
  label: string;
  enabled: boolean;
  trigger: AutomationTrigger;
  actions: AutomationAction[];
}

export interface AutomationCatalog {
  obsScenes: string[];
  obsSourcesByScene: Record<string, string[]>;
  mediaIds: string[];
  variables: string[];
  mediaEnabled: boolean;
  reducedMotion: boolean;
}

export type AutomationIssueSeverity = "error" | "warning";

export interface AutomationValidationIssue {
  severity: AutomationIssueSeverity;
  code:
    | "rule.duplicate"
    | "rule.empty"
    | "obs.scene.unknown"
    | "obs.source.unknown"
    | "media.unknown"
    | "media.disabled"
    | "motion.reduced"
    | "wait.duration"
    | "variable.unknown"
    | "automation.target.unknown"
    | "automation.loop";
  ruleId: string;
  actionId?: string;
  message: string;
}

export interface AutomationValidationSummary {
  issues: AutomationValidationIssue[];
  errorCount: number;
  warningCount: number;
  validRuleCount: number;
}

export interface AutomationExecutionStep {
  id: string;
  ruleId: string;
  ruleLabel: string;
  actionId: string;
  kind: AutomationExecutableActionKind;
  label: string;
  detail: string;
  action: AutomationExecutableAction;
  requiresConfirmation: boolean;
}

export interface AutomationExecutionPlan {
  trigger: AutomationTrigger;
  status: "ready" | "blocked" | "no-rules";
  ruleCount: number;
  blockedRuleIds: string[];
  issues: AutomationValidationIssue[];
  steps: AutomationExecutionStep[];
}

export type AutomationRunStatus = "ready" | "completed" | "blocked";

export type AutomationRunStepStatus = "pending" | "confirmed" | "skipped" | "automatic";

export interface AutomationRunStep extends AutomationExecutionStep {
  status: AutomationRunStepStatus;
  decidedAt: string | null;
}

export interface AutomationRun {
  id: string;
  trigger: AutomationTrigger;
  status: AutomationRunStatus;
  createdAt: string;
  completedAt: string | null;
  steps: AutomationRunStep[];
  blockedRuleIds: string[];
}

export type AutomationRunDecision = "confirm" | "skip";

export interface AutomationRunEffect {
  id: string;
  runId: string;
  stepId: string;
  ruleId: string;
  ruleLabel: string;
  actionId: string;
  kind: AutomationExecutableActionKind;
  label: string;
  detail: string;
  action: AutomationExecutableAction;
  emittedAt: string;
  status: "mocked";
}

export type AutomationDispatchAdapter = "obs" | "media" | "timer" | "variable";

export type AutomationDispatchAvailability = "mock" | "live" | "unavailable";

export interface AutomationDispatchCapabilities {
  obs: AutomationDispatchAvailability;
  media: AutomationDispatchAvailability;
  timer: AutomationDispatchAvailability;
  variable: AutomationDispatchAvailability;
}

export interface AutomationDispatchItem {
  id: string;
  effectId: string;
  adapter: AutomationDispatchAdapter;
  status: "ready" | "blocked";
  mode: Exclude<AutomationDispatchAvailability, "unavailable"> | null;
  message: string;
}

export interface AutomationDispatchPlan {
  status: "ready" | "blocked" | "empty";
  itemCount: number;
  readyCount: number;
  blockedCount: number;
  items: AutomationDispatchItem[];
}

export type AutomationDispatchReceiptStatus = "mocked" | "blocked";

export interface AutomationDispatchReceipt {
  id: string;
  batchId: string;
  dispatchItemId: string;
  effectId: string;
  adapter: AutomationDispatchAdapter;
  status: AutomationDispatchReceiptStatus;
  mode: Exclude<AutomationDispatchAvailability, "unavailable"> | null;
  dispatchedAt: string;
  message: string;
}

export interface AutomationDispatchBatch {
  id: string;
  status: "completed" | "blocked" | "empty";
  createdAt: string;
  itemCount: number;
  mockedCount: number;
  blockedCount: number;
  receipts: AutomationDispatchReceipt[];
}

const maxWaitDurationMs = 10 * 60 * 1000;

export function validateAutomationRules(
  rules: AutomationRule[],
  catalog: AutomationCatalog
): AutomationValidationSummary {
  const issues: AutomationValidationIssue[] = [];
  const ruleIds = new Set<string>();
  const duplicateRuleIds = new Set<string>();

  for (const rule of rules) {
    if (!rule.id.trim() || !rule.label.trim()) {
      issues.push({
        severity: "error",
        code: "rule.empty",
        ruleId: rule.id,
        message: "Rule id and label are required."
      });
    }

    if (ruleIds.has(rule.id)) {
      duplicateRuleIds.add(rule.id);
    }

    ruleIds.add(rule.id);
  }

  for (const ruleId of duplicateRuleIds) {
    issues.push({
      severity: "error",
      code: "rule.duplicate",
      ruleId,
      message: `Automation rule ${ruleId} is duplicated.`
    });
  }

  const knownScenes = new Set(catalog.obsScenes);
  const knownMediaIds = new Set(catalog.mediaIds);
  const knownVariables = new Set(catalog.variables);

  for (const rule of rules) {
    for (const action of rule.actions) {
      if (action.kind === "obs.scene.switch") {
        if (!knownScenes.has(action.sceneName)) {
          issues.push({
            severity: "error",
            code: "obs.scene.unknown",
            ruleId: rule.id,
            actionId: action.id,
            message: `OBS scene "${action.sceneName}" is not in the catalog.`
          });
        }
        continue;
      }

      if (action.kind === "obs.source.show") {
        const sceneSources = catalog.obsSourcesByScene[action.sceneName];

        if (!knownScenes.has(action.sceneName)) {
          issues.push({
            severity: "error",
            code: "obs.scene.unknown",
            ruleId: rule.id,
            actionId: action.id,
            message: `OBS scene "${action.sceneName}" is not in the catalog.`
          });
        } else if (!sceneSources?.includes(action.sourceName)) {
          issues.push({
            severity: "error",
            code: "obs.source.unknown",
            ruleId: rule.id,
            actionId: action.id,
            message: `OBS source "${action.sourceName}" is not in scene "${action.sceneName}".`
          });
        }
        continue;
      }

      if (action.kind === "media.play") {
        if (!knownMediaIds.has(action.mediaId)) {
          issues.push({
            severity: "error",
            code: "media.unknown",
            ruleId: rule.id,
            actionId: action.id,
            message: `Media "${action.mediaId}" is not in the catalog.`
          });
        }

        if (!catalog.mediaEnabled) {
          issues.push({
            severity: "error",
            code: "media.disabled",
            ruleId: rule.id,
            actionId: action.id,
            message: "Media playback is disabled for this project."
          });
        }

        if (catalog.reducedMotion && action.motion !== "none") {
          issues.push({
            severity: "warning",
            code: "motion.reduced",
            ruleId: rule.id,
            actionId: action.id,
            message: `Media "${action.mediaId}" uses motion while reduced motion is enabled.`
          });
        }
        continue;
      }

      if (action.kind === "wait") {
        if (!Number.isFinite(action.durationMs) || action.durationMs < 0 || action.durationMs > maxWaitDurationMs) {
          issues.push({
            severity: "error",
            code: "wait.duration",
            ruleId: rule.id,
            actionId: action.id,
            message: "Wait duration must be between 0 ms and 10 minutes."
          });
        }
        continue;
      }

      if (action.kind === "variable.set") {
        if (!knownVariables.has(action.variableName)) {
          issues.push({
            severity: "error",
            code: "variable.unknown",
            ruleId: rule.id,
            actionId: action.id,
            message: `Variable "${action.variableName}" is not in the catalog.`
          });
        }
        continue;
      }

      if (!ruleIds.has(action.ruleId)) {
        issues.push({
          severity: "error",
          code: "automation.target.unknown",
          ruleId: rule.id,
          actionId: action.id,
          message: `Automation rule "${action.ruleId}" does not exist.`
        });
      }
    }
  }

  issues.push(...detectAutomationLoops(rules));

  const errorCount = issues.filter((issue) => issue.severity === "error").length;
  const warningCount = issues.filter((issue) => issue.severity === "warning").length;
  const invalidRuleIds = new Set(
    issues.filter((issue) => issue.severity === "error").map((issue) => issue.ruleId)
  );

  return {
    issues,
    errorCount,
    warningCount,
    validRuleCount: rules.filter((rule) => rule.enabled && !invalidRuleIds.has(rule.id)).length
  };
}

export function prepareAutomationExecutionPlan(
  rules: AutomationRule[],
  catalog: AutomationCatalog,
  trigger: AutomationTrigger
): AutomationExecutionPlan {
  const validation = validateAutomationRules(rules, catalog);
  const rulesById = new Map(rules.map((rule) => [rule.id, rule]));
  const triggerRules = rules.filter((rule) => rule.enabled && rule.trigger === trigger);

  if (triggerRules.length === 0) {
    return {
      trigger,
      status: "no-rules",
      ruleCount: 0,
      blockedRuleIds: [],
      issues: [],
      steps: []
    };
  }

  const reachableRuleIds = collectReachableRuleIds(triggerRules, rulesById);
  const reachableIssues = validation.issues.filter((issue) => reachableRuleIds.has(issue.ruleId));
  const blockedRuleIds = Array.from(
    new Set(
      reachableIssues
        .filter((issue) => issue.severity === "error")
        .map((issue) => issue.ruleId)
    )
  );
  const steps = triggerRules.flatMap((rule) =>
    buildExecutionSteps(rule, rulesById, new Set(blockedRuleIds), [])
  );

  return {
    trigger,
    status: blockedRuleIds.length > 0 ? "blocked" : "ready",
    ruleCount: triggerRules.length,
    blockedRuleIds,
    issues: reachableIssues,
    steps
  };
}

export function createAutomationRun(
  plan: AutomationExecutionPlan,
  now = new Date().toISOString()
): AutomationRun {
  if (plan.status !== "ready") {
    return {
      id: buildAutomationRunId(plan.trigger, now),
      trigger: plan.trigger,
      status: "blocked",
      createdAt: now,
      completedAt: null,
      steps: [],
      blockedRuleIds: plan.blockedRuleIds
    };
  }

  const steps: AutomationRunStep[] = plan.steps.map((step) => ({
    ...step,
    status: step.requiresConfirmation ? "pending" : "automatic",
    decidedAt: step.requiresConfirmation ? null : now
  }));
  const hasPendingSteps = steps.some((step) => step.status === "pending");

  return {
    id: buildAutomationRunId(plan.trigger, now),
    trigger: plan.trigger,
    status: hasPendingSteps ? "ready" : "completed",
    createdAt: now,
    completedAt: hasPendingSteps ? null : now,
    steps,
    blockedRuleIds: []
  };
}

export function decideAutomationRunStep(
  run: AutomationRun,
  stepId: string,
  decision: AutomationRunDecision,
  now = new Date().toISOString()
): AutomationRun {
  if (run.status !== "ready") {
    return run;
  }

  let changed = false;
  const steps: AutomationRunStep[] = run.steps.map((step): AutomationRunStep => {
    if (step.id !== stepId || step.status !== "pending") {
      return step;
    }

    changed = true;
    const status: AutomationRunStepStatus = decision === "confirm" ? "confirmed" : "skipped";

    return {
      ...step,
      status,
      decidedAt: now
    };
  });

  if (!changed) {
    return run;
  }

  const hasPendingSteps = steps.some((step) => step.status === "pending");

  return {
    ...run,
    status: hasPendingSteps ? "ready" : "completed",
    completedAt: hasPendingSteps ? run.completedAt : now,
    steps
  };
}

export function buildAutomationRunEffects(run: AutomationRun): AutomationRunEffect[] {
  if (run.status === "blocked") {
    return [];
  }

  return run.steps
    .filter((step) => step.status === "automatic" || step.status === "confirmed")
    .map((step): AutomationRunEffect => ({
      id: `${run.id}:${step.id}:effect`,
      runId: run.id,
      stepId: step.id,
      ruleId: step.ruleId,
      ruleLabel: step.ruleLabel,
      actionId: step.actionId,
      kind: step.kind,
      label: step.label,
      detail: step.detail,
      action: step.action,
      emittedAt: step.decidedAt ?? run.createdAt,
      status: "mocked"
    }));
}

export function prepareAutomationDispatchPlan(
  effects: AutomationRunEffect[],
  capabilities: AutomationDispatchCapabilities
): AutomationDispatchPlan {
  const items = effects.map((effect): AutomationDispatchItem => {
    const adapter = automationDispatchAdapterForEffect(effect);
    const availability = capabilities[adapter];

    if (availability === "unavailable") {
      return {
        id: `${effect.id}:dispatch`,
        effectId: effect.id,
        adapter,
        status: "blocked",
        mode: null,
        message: `${automationDispatchAdapterLabel(adapter)} adapter is unavailable.`
      };
    }

    return {
      id: `${effect.id}:dispatch`,
      effectId: effect.id,
      adapter,
      status: "ready",
      mode: availability,
      message: `Ready for ${availability} ${automationDispatchAdapterLabel(adapter)} dispatch.`
    };
  });
  const blockedCount = items.filter((item) => item.status === "blocked").length;
  const readyCount = items.length - blockedCount;

  return {
    status: items.length === 0 ? "empty" : blockedCount > 0 ? "blocked" : "ready",
    itemCount: items.length,
    readyCount,
    blockedCount,
    items
  };
}

export function createAutomationDispatchBatch(
  plan: AutomationDispatchPlan,
  now = new Date().toISOString()
): AutomationDispatchBatch {
  const batchId = `dispatch-${now.replace(/[^a-zA-Z0-9]/g, "")}`;

  if (plan.items.length === 0) {
    return {
      id: batchId,
      status: "empty",
      createdAt: now,
      itemCount: 0,
      mockedCount: 0,
      blockedCount: 0,
      receipts: []
    };
  }

  const receipts = plan.items.map((item): AutomationDispatchReceipt => {
    if (item.status === "blocked") {
      return {
        id: `${batchId}:${item.id}`,
        batchId,
        dispatchItemId: item.id,
        effectId: item.effectId,
        adapter: item.adapter,
        status: "blocked",
        mode: null,
        dispatchedAt: now,
        message: `Dispatch blocked: ${item.message}`
      };
    }

    return {
      id: `${batchId}:${item.id}`,
      batchId,
      dispatchItemId: item.id,
      effectId: item.effectId,
      adapter: item.adapter,
      status: "mocked",
      mode: item.mode,
      dispatchedAt: now,
      message: `Mock ${item.mode} ${automationDispatchAdapterLabel(item.adapter)} dispatch recorded.`
    };
  });
  const blockedCount = receipts.filter((receipt) => receipt.status === "blocked").length;
  const mockedCount = receipts.length - blockedCount;

  return {
    id: batchId,
    status: blockedCount > 0 ? "blocked" : "completed",
    createdAt: now,
    itemCount: receipts.length,
    mockedCount,
    blockedCount,
    receipts
  };
}

function collectReachableRuleIds(
  rootRules: AutomationRule[],
  rulesById: Map<string, AutomationRule>
): Set<string> {
  const reachableRuleIds = new Set<string>();

  function visit(rule: AutomationRule): void {
    if (reachableRuleIds.has(rule.id)) {
      return;
    }

    reachableRuleIds.add(rule.id);

    for (const action of rule.actions) {
      if (action.kind === "automation.run") {
        const targetRule = rulesById.get(action.ruleId);
        if (targetRule?.enabled) {
          visit(targetRule);
        }
      }
    }
  }

  for (const rule of rootRules) {
    visit(rule);
  }

  return reachableRuleIds;
}

function buildExecutionSteps(
  rule: AutomationRule,
  rulesById: Map<string, AutomationRule>,
  blockedRuleIds: Set<string>,
  path: string[]
): AutomationExecutionStep[] {
  if (blockedRuleIds.has(rule.id) || path.includes(rule.id)) {
    return [];
  }

  const steps: AutomationExecutionStep[] = [];

  for (const action of rule.actions) {
    if (action.kind === "automation.run") {
      const targetRule = rulesById.get(action.ruleId);
      if (targetRule?.enabled) {
        steps.push(...buildExecutionSteps(targetRule, rulesById, blockedRuleIds, [...path, rule.id]));
      }
      continue;
    }

    steps.push({
      id: `${rule.id}:${action.id}`,
      ruleId: rule.id,
      ruleLabel: rule.label,
      actionId: action.id,
      kind: action.kind,
      label: automationActionLabel(action),
      detail: automationActionDetail(action),
      action,
      requiresConfirmation: action.kind !== "wait" && action.kind !== "variable.set"
    });
  }

  return steps;
}

function automationActionLabel(action: AutomationExecutableAction): string {
  if (action.kind === "obs.scene.switch") {
    return "Changer de scène OBS";
  }

  if (action.kind === "obs.source.show") {
    return "Afficher une source OBS";
  }

  if (action.kind === "media.play") {
    return "Jouer un média";
  }

  if (action.kind === "wait") {
    return "Attendre";
  }

  return "Définir une variable";
}

function automationActionDetail(action: AutomationExecutableAction): string {
  if (action.kind === "obs.scene.switch") {
    return action.sceneName;
  }

  if (action.kind === "obs.source.show") {
    return `${action.sceneName} · ${action.sourceName}`;
  }

  if (action.kind === "media.play") {
    return `${action.mediaId} · motion ${action.motion}`;
  }

  if (action.kind === "wait") {
    return `${action.durationMs} ms`;
  }

  return `${action.variableName} = ${action.value}`;
}

function automationDispatchAdapterForEffect(effect: AutomationRunEffect): AutomationDispatchAdapter {
  if (effect.kind === "obs.scene.switch" || effect.kind === "obs.source.show") {
    return "obs";
  }

  if (effect.kind === "media.play") {
    return "media";
  }

  if (effect.kind === "wait") {
    return "timer";
  }

  return "variable";
}

function automationDispatchAdapterLabel(adapter: AutomationDispatchAdapter): string {
  if (adapter === "obs") {
    return "OBS";
  }

  if (adapter === "media") {
    return "media";
  }

  if (adapter === "timer") {
    return "timer";
  }

  return "variable";
}

function detectAutomationLoops(rules: AutomationRule[]): AutomationValidationIssue[] {
  const graph = new Map<string, string[]>();

  for (const rule of rules) {
    graph.set(
      rule.id,
      rule.actions
        .filter((action): action is Extract<AutomationAction, { kind: "automation.run" }> =>
          action.kind === "automation.run"
        )
        .map((action) => action.ruleId)
    );
  }

  const issues: AutomationValidationIssue[] = [];
  const visited = new Set<string>();
  const visiting = new Set<string>();
  const loopRoots = new Set<string>();

  function visit(ruleId: string, path: string[]): void {
    if (visiting.has(ruleId)) {
      const loopStart = path.indexOf(ruleId);
      const loop = path.slice(loopStart).concat(ruleId);
      for (const loopRuleId of loop) {
        loopRoots.add(loopRuleId);
      }
      return;
    }

    if (visited.has(ruleId) || !graph.has(ruleId)) {
      return;
    }

    visiting.add(ruleId);
    for (const targetRuleId of graph.get(ruleId) ?? []) {
      visit(targetRuleId, [...path, ruleId]);
    }
    visiting.delete(ruleId);
    visited.add(ruleId);
  }

  for (const rule of rules) {
    visit(rule.id, []);
  }

  for (const ruleId of loopRoots) {
    issues.push({
      severity: "error",
      code: "automation.loop",
      ruleId,
      message: `Automation rule "${ruleId}" is part of a loop.`
    });
  }

  return issues;
}

function buildAutomationRunId(trigger: AutomationTrigger, now: string): string {
  return `run-${trigger}-${now.replace(/[^a-zA-Z0-9]/g, "")}`;
}
