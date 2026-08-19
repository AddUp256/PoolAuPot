import { describe, expect, it } from "vitest";
import { deduceInitialFeatureManifest } from "./featureManifestMigration";
import type { AutomationRule } from "./automation";

function ruleWithAction(kind: AutomationRule["actions"][number]["kind"]): AutomationRule {
  const action =
    kind === "obs.scene.switch"
      ? { id: "a", kind, sceneName: "Stream principal" as const }
      : kind === "obs.source.show"
        ? { id: "a", kind, sceneName: "Stream principal" as const, sourceName: "Chat" as const }
        : { id: "a", kind: "wait" as const, durationMs: 100 };

  return {
    id: "rule_1",
    label: "Test rule",
    enabled: true,
    trigger: "manual",
    actions: [action]
  };
}

describe("deduceInitialFeatureManifest (UX-R15)", () => {
  it("only turns on OBS when a saved automation rule actually references an OBS action", () => {
    const withoutObs = deduceInitialFeatureManifest({
      automationRules: [ruleWithAction("wait")],
      acquisitionMode: null
    });
    const withObsScene = deduceInitialFeatureManifest({
      automationRules: [ruleWithAction("obs.scene.switch")],
      acquisitionMode: null
    });
    const withObsSource = deduceInitialFeatureManifest({
      automationRules: [ruleWithAction("obs.source.show")],
      acquisitionMode: null
    });

    expect(withoutObs.obs).toBe(false);
    expect(withObsScene.obs).toBe(true);
    expect(withObsSource.obs).toBe(true);
  });

  it("turns on the matching external automation channel from the installation's acquisition mode", () => {
    const direct = deduceInitialFeatureManifest({ automationRules: [], acquisitionMode: "direct" });
    const streamerBot = deduceInitialFeatureManifest({
      automationRules: [],
      acquisitionMode: "streamerbot"
    });
    const mixItUp = deduceInitialFeatureManifest({ automationRules: [], acquisitionMode: "mixitup" });

    expect(direct.externalAutomation).toEqual({ streamerBot: false, mixItUp: false });
    expect(streamerBot.externalAutomation).toEqual({ streamerBot: true, mixItUp: false });
    expect(mixItUp.externalAutomation).toEqual({ streamerBot: false, mixItUp: true });
  });

  it("only claims draw types the engine actually implements, unlike the all-on fallback", () => {
    const manifest = deduceInitialFeatureManifest({ automationRules: [], acquisitionMode: null });

    expect(manifest.draw.weighted).toBe(true);
    expect(manifest.draw.weightedStructured).toBe(true);
    expect(manifest.draw.bracket).toBe(false);
    expect(manifest.draw.swiss).toBe(false);
    expect(manifest.draw.singleElimination).toBe(false);
  });

  it("keeps registration channels and core mechanics visible rather than guessing them away", () => {
    const manifest = deduceInitialFeatureManifest({ automationRules: [], acquisitionMode: null });

    expect(manifest.registration).toEqual({ manual: true, csv: true, twitch: true, youtube: true });
    expect(manifest.seasons).toBe(true);
    expect(manifest.queue).toBe(true);
    expect(manifest.publicLeaderboard).toBe(true);
  });
});
