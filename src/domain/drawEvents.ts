import type { DrawRun } from "./drawEngine";
import type { DomainEventType } from "./events";

export type DrawMode = "test" | "official";

export function drawEventTypeForRun(
  mode: DrawMode,
  status: DrawRun["status"]
): DomainEventType {
  if (status === "blocked") {
    return "draw.blocked";
  }

  return mode === "official" ? "draw.completed" : "draw.tested";
}
