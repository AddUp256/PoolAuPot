import { describe, expect, it } from "vitest";
import { drawEventTypeForRun } from "./drawEvents";

describe("draw event mapping", () => {
  it("keeps test draws separate from official completed draws", () => {
    expect(drawEventTypeForRun("test", "completed")).toBe("draw.tested");
    expect(drawEventTypeForRun("official", "completed")).toBe("draw.completed");
  });

  it("uses a dedicated blocked draw event for both modes", () => {
    expect(drawEventTypeForRun("test", "blocked")).toBe("draw.blocked");
    expect(drawEventTypeForRun("official", "blocked")).toBe("draw.blocked");
  });
});
