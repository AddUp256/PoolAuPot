import { describe, expect, it } from "vitest";
import {
  defaultChatIntegrationPermissions,
  evaluateChatIntegration
} from "./chatIntegrations";

describe("chatIntegrations", () => {
  it("keeps mocked integrations readable without live permissions", () => {
    expect(
      evaluateChatIntegration({
        platform: "twitch",
        enabled: true,
        mode: "mock",
        connected: false,
        grantedPermissions: [],
        requiredPermissions: defaultChatIntegrationPermissions.twitch
      })
    ).toMatchObject({
      state: "mock",
      canReadMessages: true,
      missingPermissions: ["chat:read"]
    });
  });

  it("reports disconnected live integrations before permissions are useful", () => {
    expect(
      evaluateChatIntegration({
        platform: "youtube",
        enabled: true,
        mode: "live",
        connected: false,
        grantedPermissions: [],
        requiredPermissions: defaultChatIntegrationPermissions.youtube
      })
    ).toMatchObject({
      state: "disconnected",
      canReadMessages: false,
      missingPermissions: ["youtube.liveChatMessages.readonly"]
    });
  });

  it("reports connected integrations with missing permissions", () => {
    expect(
      evaluateChatIntegration({
        platform: "twitch",
        enabled: true,
        mode: "live",
        connected: true,
        grantedPermissions: [],
        requiredPermissions: defaultChatIntegrationPermissions.twitch
      })
    ).toMatchObject({
      state: "permission-missing",
      canReadMessages: false
    });
  });

  it("reports live integrations as connected when every permission is granted", () => {
    expect(
      evaluateChatIntegration({
        platform: "youtube",
        enabled: true,
        mode: "live",
        connected: true,
        grantedPermissions: defaultChatIntegrationPermissions.youtube,
        requiredPermissions: defaultChatIntegrationPermissions.youtube
      })
    ).toMatchObject({
      state: "connected",
      canReadMessages: true,
      missingPermissions: []
    });
  });
});
