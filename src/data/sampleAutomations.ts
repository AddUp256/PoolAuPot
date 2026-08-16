import type { AutomationCatalog, AutomationRule } from "../domain/automation";

export const sampleAutomationCatalog: AutomationCatalog = {
  obsScenes: ["Stream principal", "Intermission", "Classement"],
  obsSourcesByScene: {
    "Stream principal": ["Camera", "Chat", "Overlay tirage"],
    Intermission: ["Planning", "Chat"],
    Classement: ["Tableau classement"]
  },
  mediaIds: ["ding", "draw-fanfare"],
  variables: ["lastParticipant", "lastWinner", "drawSeed"],
  mediaEnabled: true,
  reducedMotion: false
};

export const sampleAutomationRules: AutomationRule[] = [
  {
    id: "chat-join-overlay",
    label: "Overlay join chat",
    enabled: true,
    trigger: "participation.joined",
    actions: [
      {
        id: "set-last-participant",
        kind: "variable.set",
        variableName: "lastParticipant",
        value: "{{participant.displayName}}"
      },
      {
        id: "show-chat",
        kind: "obs.source.show",
        sceneName: "Stream principal",
        sourceName: "Chat"
      },
      {
        id: "ding",
        kind: "media.play",
        mediaId: "ding",
        motion: "subtle"
      }
    ]
  },
  {
    id: "draw-reveal",
    label: "Révélation tirage",
    enabled: true,
    trigger: "draw.completed",
    actions: [
      {
        id: "switch-draw-scene",
        kind: "obs.scene.switch",
        sceneName: "Tirage live"
      },
      {
        id: "set-draw-seed",
        kind: "variable.set",
        variableName: "drawSeed",
        value: "{{draw.seed}}"
      }
    ]
  },
  {
    id: "match-result-lower-third",
    label: "Lower third résultat",
    enabled: true,
    trigger: "match.result.recorded",
    actions: [
      {
        id: "set-winner-name",
        kind: "variable.set",
        variableName: "winnerName",
        value: "{{match.winner}}"
      },
      {
        id: "wait-short",
        kind: "wait",
        durationMs: 2500
      }
    ]
  },
  {
    id: "loop-a",
    label: "Boucle A",
    enabled: false,
    trigger: "manual",
    actions: [
      {
        id: "run-loop-b",
        kind: "automation.run",
        ruleId: "loop-b"
      }
    ]
  },
  {
    id: "loop-b",
    label: "Boucle B",
    enabled: false,
    trigger: "manual",
    actions: [
      {
        id: "run-loop-a",
        kind: "automation.run",
        ruleId: "loop-a"
      }
    ]
  }
];
