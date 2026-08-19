import type { AcquisitionMode, ProjectFeatureManifest } from "../infrastructure/localPersistence";
import type { AutomationRule } from "./automation";

export interface FeatureManifestDeductionInput {
  automationRules: AutomationRule[];
  acquisitionMode: AcquisitionMode | null;
}

/**
 * UX-R15: existing projects created before the Feature Manifest existed
 * have `configuredAt: null` -- previously the app silently fell back to
 * "everything on" (see App.tsx's defaultFeatureManifest), the exact
 * developer-cockpit default this whole refonte corrects for new projects.
 * This deduces a real starting point from data the project already has,
 * rather than guessing or defaulting to "show everything":
 * - `obs` follows whether any saved automation rule actually references an
 *   OBS action (`obs.scene.switch` / `obs.source.show`) -- real evidence,
 *   not a guess.
 * - `externalAutomation` follows the installation's acquisition mode
 *   (UX-R11) if it's already been set to Streamer.bot or Mix It Up.
 * - Draw types are set honestly against what src/domain/drawEngine.ts
 *   actually implements (weighted only) rather than the misleading
 *   "true" every unbuilt draw type carries in the all-on fallback.
 * - Everything else (registration channels, seasons, queue, dice, chat
 *   automation, synchronization, public leaderboard) has no reliable
 *   per-project signal available client-side, so it stays visible rather
 *   than risk hiding something the project is already actively using --
 *   the same "don't guess your way into hiding real functionality"
 *   principle the creation wizard's own conservative defaults follow in
 *   the other direction (opt-in for a *new* project, not opt-out for an
 *   existing one).
 */
export function deduceInitialFeatureManifest(
  input: FeatureManifestDeductionInput
): Omit<ProjectFeatureManifest, "configuredAt"> {
  const usesObs = input.automationRules.some((rule) =>
    rule.actions.some((action) => action.kind === "obs.scene.switch" || action.kind === "obs.source.show")
  );

  return {
    schemaVersion: 1,
    seasons: true,
    publicLeaderboard: true,
    registration: { manual: true, csv: true, twitch: true, youtube: true },
    queue: true,
    draw: {
      weighted: true,
      weightedStructured: true,
      bracket: false,
      swiss: false,
      roundRobin: false,
      doubleRoundRobin: false,
      singleElimination: false,
      doubleElimination: false,
      pools: false,
      seeding: false,
      teams: false,
      draft: false
    },
    allowDrawSystemSwitch: false,
    secondaryDraws: true,
    chainedDraws: false,
    dice: true,
    obs: usesObs,
    chatAutomation: true,
    externalAutomation: {
      streamerBot: input.acquisitionMode === "streamerbot",
      mixItUp: input.acquisitionMode === "mixitup"
    },
    synchronization: true
  };
}
