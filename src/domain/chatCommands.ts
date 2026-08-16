export type ChatPlatform = "twitch" | "youtube";
export type ChatCommandKind = "register" | "join" | "leave" | "unknown";
export type ActionableChatCommandKind = Exclude<ChatCommandKind, "unknown">;

export interface ChatMessage {
  id: string;
  platform: ChatPlatform;
  authorDisplayName: string;
  authorStableId: string;
  text: string;
  receivedAt: string;
}

export interface ParsedChatCommand {
  kind: ChatCommandKind;
  command: string;
  gameName: string | null;
  platform: ChatPlatform;
  stablePlatformId: string;
  displayName: string;
  messageId: string;
  receivedAt: string;
  rawText: string;
}

export interface ActionableParsedChatCommand extends ParsedChatCommand {
  kind: ActionableChatCommandKind;
}

const commandKinds: Record<string, ChatCommandKind> = {
  "!inscription": "register",
  "!register": "register",
  "!join": "join",
  "!leave": "leave"
};

export function parseChatCommand(message: ChatMessage): ParsedChatCommand {
  const rawText = message.text;
  const trimmedText = rawText.trim();
  const [rawCommand = "", ...argumentParts] = trimmedText.split(/\s+/);
  const command = rawCommand.startsWith("!") ? rawCommand.toLocaleLowerCase("fr") : "";
  const kind = commandKinds[command] ?? "unknown";
  const argumentText = argumentParts.join(" ").trim();
  const fallbackName = message.authorDisplayName.trim() || message.authorStableId.trim();

  return {
    kind,
    command,
    gameName: kind === "register" ? argumentText || fallbackName || null : null,
    platform: message.platform,
    stablePlatformId: message.authorStableId,
    displayName: message.authorDisplayName,
    messageId: message.id,
    receivedAt: message.receivedAt,
    rawText
  };
}

export function isActionableChatCommand(
  command: ParsedChatCommand
): command is ActionableParsedChatCommand {
  return command.kind !== "unknown";
}
