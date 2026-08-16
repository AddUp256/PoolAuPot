import type { ChatPlatform } from "./chatCommands";

export type ChatIntegrationMode = "mock" | "live";
export type ChatIntegrationState =
  | "disabled"
  | "mock"
  | "connected"
  | "disconnected"
  | "permission-missing";

export interface ChatIntegrationConfig {
  platform: ChatPlatform;
  enabled: boolean;
  mode: ChatIntegrationMode;
  connected: boolean;
  grantedPermissions: string[];
  requiredPermissions: string[];
}

export interface ChatIntegrationHealth {
  platform: ChatPlatform;
  mode: ChatIntegrationMode;
  state: ChatIntegrationState;
  connected: boolean;
  requiredPermissions: string[];
  grantedPermissions: string[];
  missingPermissions: string[];
  canReadMessages: boolean;
}

export const defaultChatIntegrationPermissions: Record<ChatPlatform, string[]> = {
  twitch: ["chat:read"],
  youtube: ["youtube.liveChatMessages.readonly"]
};

export function evaluateChatIntegration(config: ChatIntegrationConfig): ChatIntegrationHealth {
  const requiredPermissions = uniquePermissions(config.requiredPermissions);
  const grantedPermissions = uniquePermissions(config.grantedPermissions);
  const granted = new Set(grantedPermissions);
  const missingPermissions = requiredPermissions.filter((permission) => !granted.has(permission));

  if (!config.enabled) {
    return {
      platform: config.platform,
      mode: config.mode,
      state: "disabled",
      connected: false,
      requiredPermissions,
      grantedPermissions,
      missingPermissions,
      canReadMessages: false
    };
  }

  if (config.mode === "mock") {
    return {
      platform: config.platform,
      mode: config.mode,
      state: "mock",
      connected: false,
      requiredPermissions,
      grantedPermissions,
      missingPermissions,
      canReadMessages: true
    };
  }

  if (!config.connected) {
    return {
      platform: config.platform,
      mode: config.mode,
      state: "disconnected",
      connected: false,
      requiredPermissions,
      grantedPermissions,
      missingPermissions,
      canReadMessages: false
    };
  }

  if (missingPermissions.length > 0) {
    return {
      platform: config.platform,
      mode: config.mode,
      state: "permission-missing",
      connected: true,
      requiredPermissions,
      grantedPermissions,
      missingPermissions,
      canReadMessages: false
    };
  }

  return {
    platform: config.platform,
    mode: config.mode,
    state: "connected",
    connected: true,
    requiredPermissions,
    grantedPermissions,
    missingPermissions,
    canReadMessages: true
  };
}

export function evaluateChatIntegrations(
  configs: ChatIntegrationConfig[]
): ChatIntegrationHealth[] {
  return configs.map(evaluateChatIntegration);
}

function uniquePermissions(permissions: string[]): string[] {
  return Array.from(
    new Set(
      permissions
        .map((permission) => permission.trim())
        .filter((permission) => permission.length > 0)
    )
  );
}
