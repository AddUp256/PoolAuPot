import type { ChatMessage, ChatPlatform } from "../domain/chatCommands";

export interface BuildMockChatMessageInput {
  platform: ChatPlatform;
  authorDisplayName: string;
  authorStableId?: string;
  text: string;
  id?: string;
  now?: string;
}

export interface MockChatScenario {
  label: string;
  platform: ChatPlatform;
  authorDisplayName: string;
  authorStableId: string;
  text: string;
}

export const mockChatScenarios: MockChatScenario[] = [
  {
    label: "Twitch join",
    platform: "twitch",
    authorDisplayName: "DragonYGO",
    authorStableId: "tw_dragon",
    text: "!join"
  },
  {
    label: "YouTube leave",
    platform: "youtube",
    authorDisplayName: "Mistral",
    authorStableId: "yt_mistral",
    text: "!leave"
  },
  {
    label: "Inscription",
    platform: "twitch",
    authorDisplayName: "NewChallenger",
    authorStableId: "tw_new_challenger",
    text: "!inscription NewChallenger"
  },
  {
    label: "Commande ignorée",
    platform: "youtube",
    authorDisplayName: "Iris",
    authorStableId: "yt_iris",
    text: "!decklist Iris Control"
  }
];

export function buildMockChatMessage(input: BuildMockChatMessageInput): ChatMessage {
  const receivedAt = input.now ?? new Date().toISOString();
  const displayName = input.authorDisplayName.trim() || "Viewer";
  const stablePlatformId =
    input.authorStableId?.trim() || `${input.platform}_${slugifyMockIdentity(displayName)}`;

  return {
    id: input.id ?? `chat_${compactTimestamp(receivedAt)}_${slugifyMockIdentity(stablePlatformId)}`,
    platform: input.platform,
    authorDisplayName: displayName,
    authorStableId: stablePlatformId,
    text: input.text,
    receivedAt
  };
}

function compactTimestamp(value: string): string {
  return value.replace(/\D/g, "").slice(0, 17) || `${Date.now()}`;
}

function slugifyMockIdentity(value: string): string {
  return (
    value
      .normalize("NFKD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLocaleLowerCase("fr")
      .replace(/[^a-z0-9]+/g, "_")
      .replace(/^_+|_+$/g, "") || "viewer"
  );
}
