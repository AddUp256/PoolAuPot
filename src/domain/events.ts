import { createEntityId, type EntityId } from "./ids";

export type DomainEventType =
  | "project.created"
  | "season.created"
  | "participant.registered"
  | "participant.csv_import.rolled_back"
  | "participant.status.changed"
  | "participant.display_name.changed"
  | "participant.archived_for_deletion"
  | "participant.deleted"
  | "identity.link.requested"
  | "identity.linked"
  | "identity.link.approved"
  | "identity.link.rejected"
  | "participation.opened"
  | "participation.joined"
  | "participation.left"
  | "draw.tested"
  | "draw.blocked"
  | "draw.completed"
  | "dice.rolled"
  | "match.result.recorded"
  | "leaderboard.updated"
  | "configuration.changed"
  | "sync.conflict.detected";

export interface DomainEvent<TPayload = unknown> {
  id: EntityId;
  type: DomainEventType;
  projectId: EntityId;
  seasonId?: EntityId;
  actorId: EntityId;
  installationId: EntityId;
  occurredAt: string;
  payload: TPayload;
}

export function createDomainEvent<TPayload>(
  input: Omit<DomainEvent<TPayload>, "id" | "occurredAt"> & { occurredAt?: string }
): DomainEvent<TPayload> {
  return {
    ...input,
    id: createEntityId("event"),
    occurredAt: input.occurredAt ?? new Date().toISOString()
  };
}
