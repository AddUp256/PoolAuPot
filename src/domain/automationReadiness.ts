import type {
  AutomationDispatchBatch,
  AutomationDispatchPlan,
  AutomationExecutionPlan,
  AutomationRun,
  AutomationValidationSummary
} from "./automation";
import type { ObsCatalogHealth } from "./obsCatalog";

export type AutomationReadinessStatus = "ready" | "attention" | "blocked";

export type AutomationReadinessCheckStatus = "ready" | "warning" | "pending" | "blocked";

export type AutomationReadinessCheckKey =
  | "validation"
  | "obs.catalog"
  | "execution.plan"
  | "run"
  | "effects"
  | "dispatch.preflight"
  | "dispatch.receipts";

export interface AutomationReadinessCheck {
  key: AutomationReadinessCheckKey;
  label: string;
  status: AutomationReadinessCheckStatus;
  message: string;
}

export interface AutomationReadinessReport {
  status: AutomationReadinessStatus;
  readyCount: number;
  warningCount: number;
  pendingCount: number;
  blockedCount: number;
  checks: AutomationReadinessCheck[];
}

export interface AutomationReadinessInput {
  validation: AutomationValidationSummary;
  obsCatalogHealth: ObsCatalogHealth;
  executionPlan: AutomationExecutionPlan;
  run: AutomationRun | null;
  effectCount: number;
  dispatchPlan: AutomationDispatchPlan;
  dispatchBatch: AutomationDispatchBatch | null;
  /** Feature-Manifest gate (see docs/ux-corrective-roadmap.md UX-R4) -- a
   * project that doesn't use OBS shouldn't see a readiness check for it.
   * Defaults to true so every pre-UX-R4 caller keeps its current behavior. */
  obsEnabled?: boolean;
}

export function buildAutomationReadinessReport(
  input: AutomationReadinessInput
): AutomationReadinessReport {
  const checks: AutomationReadinessCheck[] = [
    validationReadinessCheck(input.validation),
    ...(input.obsEnabled === false ? [] : [obsCatalogReadinessCheck(input.obsCatalogHealth)]),
    executionPlanReadinessCheck(input.executionPlan),
    runReadinessCheck(input.run),
    effectsReadinessCheck(input.effectCount),
    dispatchPreflightReadinessCheck(input.dispatchPlan),
    dispatchReceiptReadinessCheck(input.dispatchBatch)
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

function validationReadinessCheck(
  validation: AutomationValidationSummary
): AutomationReadinessCheck {
  if (validation.errorCount > 0) {
    return {
      key: "validation",
      label: "Validation",
      status: "blocked",
      message: `${validation.errorCount} erreur(s) à corriger`
    };
  }

  if (validation.warningCount > 0) {
    return {
      key: "validation",
      label: "Validation",
      status: "warning",
      message: `${validation.warningCount} alerte(s) à relire`
    };
  }

  return {
    key: "validation",
    label: "Validation",
    status: "ready",
    message: `${validation.validRuleCount} règle(s) valide(s)`
  };
}

function obsCatalogReadinessCheck(health: ObsCatalogHealth): AutomationReadinessCheck {
  if (health.state === "error") {
    return {
      key: "obs.catalog",
      label: "Catalogue OBS",
      status: "blocked",
      message: "Erreur de catalogue OBS"
    };
  }

  if (health.state === "stale") {
    return {
      key: "obs.catalog",
      label: "Catalogue OBS",
      status: "warning",
      message: "Catalogue OBS à resynchroniser"
    };
  }

  if (health.state === "mock" || health.state === "connected") {
    return {
      key: "obs.catalog",
      label: "Catalogue OBS",
      status: "ready",
      message: `${health.sceneCount} scène(s), ${health.sourceCount} source(s)`
    };
  }

  return {
    key: "obs.catalog",
    label: "Catalogue OBS",
    status: "pending",
    message: "Catalogue OBS non synchronisé"
  };
}

function executionPlanReadinessCheck(
  plan: AutomationExecutionPlan
): AutomationReadinessCheck {
  if (plan.status === "blocked") {
    return {
      key: "execution.plan",
      label: "Plan",
      status: "blocked",
      message: `${plan.blockedRuleIds.length} règle(s) bloquante(s)`
    };
  }

  if (plan.status === "no-rules") {
    return {
      key: "execution.plan",
      label: "Plan",
      status: "pending",
      message: "Aucune règle active pour ce déclencheur"
    };
  }

  return {
    key: "execution.plan",
    label: "Plan",
    status: "ready",
    message: `${plan.steps.length} action(s) préparée(s)`
  };
}

function runReadinessCheck(run: AutomationRun | null): AutomationReadinessCheck {
  if (!run) {
    return {
      key: "run",
      label: "Run",
      status: "pending",
      message: "Run mock non armé"
    };
  }

  if (run.status === "blocked") {
    return {
      key: "run",
      label: "Run",
      status: "blocked",
      message: `${run.blockedRuleIds.length} règle(s) bloquent le run`
    };
  }

  if (run.status === "ready") {
    const pendingStepCount = run.steps.filter((step) => step.status === "pending").length;

    return {
      key: "run",
      label: "Run",
      status: "pending",
      message: `${pendingStepCount} décision(s) en attente`
    };
  }

  return {
    key: "run",
    label: "Run",
    status: "ready",
    message: `${run.steps.length} étape(s) décidée(s)`
  };
}

function effectsReadinessCheck(effectCount: number): AutomationReadinessCheck {
  if (effectCount === 0) {
    return {
      key: "effects",
      label: "Effets",
      status: "pending",
      message: "Aucun effet mock généré"
    };
  }

  return {
    key: "effects",
    label: "Effets",
    status: "ready",
    message: `${effectCount} effet(s) mock`
  };
}

function dispatchPreflightReadinessCheck(
  plan: AutomationDispatchPlan
): AutomationReadinessCheck {
  if (plan.status === "blocked") {
    return {
      key: "dispatch.preflight",
      label: "Preflight",
      status: "blocked",
      message: `${plan.blockedCount} dispatch bloqué(s)`
    };
  }

  if (plan.status === "empty") {
    return {
      key: "dispatch.preflight",
      label: "Preflight",
      status: "pending",
      message: "Aucun dispatch à vérifier"
    };
  }

  return {
    key: "dispatch.preflight",
    label: "Preflight",
    status: "ready",
    message: `${plan.readyCount} dispatch prêt(s)`
  };
}

function dispatchReceiptReadinessCheck(
  batch: AutomationDispatchBatch | null
): AutomationReadinessCheck {
  if (!batch || batch.status === "empty") {
    return {
      key: "dispatch.receipts",
      label: "Reçus",
      status: "pending",
      message: "Aucun reçu mock"
    };
  }

  if (batch.status === "blocked") {
    return {
      key: "dispatch.receipts",
      label: "Reçus",
      status: "blocked",
      message: `${batch.blockedCount} reçu(s) bloqué(s)`
    };
  }

  return {
    key: "dispatch.receipts",
    label: "Reçus",
    status: "ready",
    message: `${batch.mockedCount} reçu(s) mock`
  };
}
