import { describe, expect, it } from "vitest";
import { isActionableChatCommand, parseChatCommand, type ChatMessage } from "./chatCommands";

const baseMessage: ChatMessage = {
  id: "chat_1",
  platform: "twitch",
  authorDisplayName: "DragonYGO",
  authorStableId: "tw_dragon",
  text: "",
  receivedAt: "2026-08-16T10:00:00.000Z"
};

describe("chatCommands", () => {
  it("parses registration with an explicit game name", () => {
    expect(
      parseChatCommand({
        ...baseMessage,
        text: "!inscription Dragon Prime"
      })
    ).toMatchObject({
      kind: "register",
      command: "!inscription",
      gameName: "Dragon Prime",
      platform: "twitch",
      stablePlatformId: "tw_dragon"
    });
  });

  it("uses the author display name when registration has no argument", () => {
    expect(
      parseChatCommand({
        ...baseMessage,
        text: "  !inscription  "
      }).gameName
    ).toBe("DragonYGO");
  });

  it("parses join and leave commands case-insensitively", () => {
    expect(parseChatCommand({ ...baseMessage, text: "!JOIN" })).toMatchObject({
      kind: "join",
      command: "!join",
      gameName: null
    });
    expect(parseChatCommand({ ...baseMessage, platform: "youtube", text: "!Leave" })).toMatchObject({
      kind: "leave",
      command: "!leave",
      platform: "youtube"
    });
  });

  it("keeps unsupported command messages as unknown", () => {
    const parsed = parseChatCommand({
      ...baseMessage,
      text: "!decklist Dragon"
    });

    expect(parsed).toMatchObject({
      kind: "unknown",
      command: "!decklist",
      gameName: null
    });
    expect(isActionableChatCommand(parsed)).toBe(false);
  });

  it("keeps non-command messages as unknown", () => {
    expect(parseChatCommand({ ...baseMessage, text: "hello stream" })).toMatchObject({
      kind: "unknown",
      command: "",
      gameName: null
    });
  });
});
