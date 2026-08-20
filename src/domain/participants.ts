import { createEntityId, type EntityId } from "./ids";

export type ParticipantStatus = "active" | "deregistered" | "banned" | "archived" | "suspended";
export type PlatformKind = "twitch" | "youtube" | "manual" | "csv";
export type UnicodeNormalization = "none" | "NFC" | "NFD" | "NFKC" | "NFKD";

export interface GameNameNormalizationRules {
  caseSensitive: boolean;
  ignoredSeparators: string[];
  trimWhitespace: boolean;
  unicode: UnicodeNormalization;
}

export interface PlatformIdentity {
  id: EntityId;
  platform: PlatformKind;
  stablePlatformId: string;
  displayName: string;
  linkedAt: string;
}

export interface Participant {
  id: EntityId;
  displayName: string;
  normalizedGameName: string;
  status: ParticipantStatus;
  identities: PlatformIdentity[];
  createdAt: string;
  updatedAt: string;
}

export interface CreateParticipantInput {
  displayName: string;
  identity?: Omit<PlatformIdentity, "id" | "linkedAt">;
  now?: string;
}

export const defaultGameNameNormalization: GameNameNormalizationRules = {
  caseSensitive: false,
  ignoredSeparators: [],
  trimWhitespace: true,
  unicode: "NFKC"
};

export function normalizeGameName(
  value: string,
  rules: GameNameNormalizationRules = defaultGameNameNormalization
): string {
  let normalized = rules.trimWhitespace ? value.trim() : value;

  if (rules.unicode !== "none") {
    normalized = normalized.normalize(rules.unicode);
  }

  if (!rules.caseSensitive) {
    normalized = normalized.toLocaleLowerCase("fr");
  }

  for (const separator of rules.ignoredSeparators) {
    if (separator.length > 0) {
      normalized = normalized.replaceAll(separator, "");
    }
  }

  return normalized;
}

export function createParticipant(
  input: CreateParticipantInput,
  rules: GameNameNormalizationRules = defaultGameNameNormalization
): Participant {
  const now = input.now ?? new Date().toISOString();
  const identities: PlatformIdentity[] = input.identity
    ? [
        {
          ...input.identity,
          id: createEntityId("identity"),
          linkedAt: now
        }
      ]
    : [];

  return {
    id: createEntityId("participant"),
    displayName: input.displayName,
    normalizedGameName: normalizeGameName(input.displayName, rules),
    status: "active",
    identities,
    createdAt: now,
    updatedAt: now
  };
}

export interface LinkDecision {
  kind: "already-linked" | "new-link" | "pending-review";
  existingParticipantId?: EntityId;
}

export function evaluateIdentityLink(
  participants: Participant[],
  displayName: string,
  platform: PlatformKind,
  stablePlatformId: string,
  rules: GameNameNormalizationRules = defaultGameNameNormalization
): LinkDecision {
  const normalizedGameName = normalizeGameName(displayName, rules);

  const sameIdentity = participants.find((participant) =>
    participant.identities.some(
      (identity) => identity.platform === platform && identity.stablePlatformId === stablePlatformId
    )
  );

  if (sameIdentity) {
    return { kind: "already-linked", existingParticipantId: sameIdentity.id };
  }

  const sameGameName = participants.find(
    (participant) => participant.normalizedGameName === normalizedGameName
  );

  if (sameGameName) {
    return { kind: "pending-review", existingParticipantId: sameGameName.id };
  }

  return { kind: "new-link" };
}
