import { describe, expect, it } from "vitest";
import { createParticipant, evaluateIdentityLink, normalizeGameName } from "./participants";

describe("participants", () => {
  it("normalizes game names with configurable rules", () => {
    expect(
      normalizeGameName(" Dragon-YGO ", {
        caseSensitive: false,
        ignoredSeparators: ["-"],
        trimWhitespace: true,
        unicode: "NFKC"
      })
    ).toBe("dragonygo");
  });

  it("creates a pending review for the same game name on another platform", () => {
    const existing = createParticipant({
      displayName: "DragonYGO",
      identity: {
        platform: "twitch",
        stablePlatformId: "tw_1",
        displayName: "DragonYGO"
      },
      now: "2026-08-15T00:00:00.000Z"
    });

    expect(evaluateIdentityLink([existing], "dragonygo", "youtube", "yt_1")).toEqual({
      kind: "pending-review",
      existingParticipantId: existing.id
    });
  });
});
