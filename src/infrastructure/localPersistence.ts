import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { AutomationRule } from "../domain/automation";
import type { ObsSceneCatalogEntry } from "../domain/obsCatalog";

type PersistenceMode = "checking" | "tauri-sqlite" | "web-preview";

export interface PersistenceHealth {
  available: boolean;
  mode: PersistenceMode;
  schemaVersion: number;
  latestSchemaVersion: number;
  journalMode: string;
  projectCount: number;
  seasonCount: number;
  participantCount: number;
  eventCount: number;
  error?: string;
}

export interface SeedSummary {
  projectId: string;
  seasonId: string;
  participantCount: number;
  eventCount: number;
}

export interface ProjectSummary {
  id: string;
  name: string;
  localState: string;
  syncMode: string;
  updatedAt: string;
  seasonCount: number;
  participantCount: number;
  eventCount: number;
}

export interface ExportSummary {
  projectId: string;
  projectName: string;
  path: string;
  bytes: number;
  participantCount: number;
  eventCount: number;
  exportedAt: string;
}

export interface ExportOfficialDrawAuditSummary {
  projectId: string;
  snapshotId: string;
  eventId: string | null;
  path: string;
  bytes: number;
  selectedCount: number;
  exportedAt: string;
}

export interface ReadOfficialDrawAuditExportSummary {
  fileName: string;
  path: string;
  exportedAt: string;
  formatVersion: number;
  projectId: string;
  seasonId: string | null;
  snapshotId: string;
  eventId: string | null;
  createdAt: string;
  actorId: string;
  installationId: string;
  seed: string | null;
  selectedCount: number;
  selectedParticipantIds: string[];
  audit: unknown;
}

export interface LocalExportSummary {
  fileName: string;
  path: string;
  bytes: number;
}

export interface ImportSummary {
  projectId: string;
  projectName: string;
  status: "imported" | "alreadyPresent";
  participantCount: number;
  eventCount: number;
}

export interface LocalParticipantSummary {
  id: string;
  projectId: string;
  displayName: string;
  normalizedGameName: string;
  status: "active" | "deregistered" | "banned" | "archived" | "suspended";
  createdAt: string;
  updatedAt: string;
  identityCount: number;
  /** Sum of every penalty ever recorded via suspendParticipant, regardless of whether the suspension itself has been lifted. Always <= 0. */
  penaltyPoints: number;
}

export interface LocalQueueEntrySummary {
  id: string;
  queueId: string;
  projectId: string;
  seasonId: string;
  participantId: string;
  participantDisplayName: string;
  state: "active" | "left";
  joinedAt: string;
  leftAt: string | null;
  source: string;
}

export interface RecordOfficialDrawSummary {
  status: "recorded";
  eventId: string;
  snapshotId: string;
  selectedCount: number;
}

export interface OfficialDrawAuditSummary {
  snapshotId: string;
  eventId: string | null;
  projectId: string;
  seasonId: string | null;
  createdAt: string;
  actorId: string;
  installationId: string;
  seed: string | null;
  selectedCount: number;
  selectedParticipantIds: string[];
  audit: unknown;
}

export interface GameNameNormalizationSettings {
  caseSensitive: boolean;
  trimWhitespace: boolean;
  unicode: "none" | "NFC" | "NFD" | "NFKC" | "NFKD";
  ignoredSeparators: string[];
}

export interface NormalizationConflictSummary {
  normalizedGameName: string;
  participants: LocalParticipantSummary[];
}

export interface UpdateNormalizationSettingsSummary {
  status: "updated" | "unchanged" | "conflict";
  settings: GameNameNormalizationSettings;
  conflicts: NormalizationConflictSummary[];
  eventId: string | null;
}

export type LeaderboardTieBreaker =
  | "points"
  | "wins"
  | "winRate"
  | "played"
  | "draws"
  | "losses"
  | "name";

export interface LeaderboardSettings {
  tieBreakers: LeaderboardTieBreaker[];
}

export interface UpdateLeaderboardSettingsSummary {
  status: "updated" | "unchanged";
  settings: LeaderboardSettings;
  eventId: string | null;
}

export interface DrawFeatures {
  weighted: boolean;
  weightedStructured: boolean;
  // The rest have no backing engine yet (see docs/ux-corrective-roadmap.md
  // §2) -- "true" here only records intent from the creation wizard, it
  // never activates any UI on its own.
  bracket: boolean;
  swiss: boolean;
  roundRobin: boolean;
  doubleRoundRobin: boolean;
  singleElimination: boolean;
  doubleElimination: boolean;
  pools: boolean;
  seeding: boolean;
  teams: boolean;
  draft: boolean;
}

export interface RegistrationFeatures {
  manual: boolean;
  csv: boolean;
  twitch: boolean;
  youtube: boolean;
}

export interface ExternalAutomationFeatures {
  streamerBot: boolean;
  mixItUp: boolean;
}

/** Persisted per-project record of which optional capabilities are enabled -- the source of truth conditional navigation (UX-R4) reads from. */
export interface ProjectFeatureManifest {
  schemaVersion: number;
  /** Null until the creation wizard (or the one-time migration prompt for pre-existing projects) has actually run. */
  configuredAt: string | null;
  seasons: boolean;
  publicLeaderboard: boolean;
  registration: RegistrationFeatures;
  queue: boolean;
  draw: DrawFeatures;
  allowDrawSystemSwitch: boolean;
  secondaryDraws: boolean;
  chainedDraws: boolean;
  dice: boolean;
  obs: boolean;
  chatAutomation: boolean;
  externalAutomation: ExternalAutomationFeatures;
  synchronization: boolean;
}

export interface UpdateFeatureManifestSummary {
  status: "updated" | "unchanged";
  manifest: ProjectFeatureManifest;
  eventId: string | null;
}

export interface ProjectAutomationRulesSummary {
  projectId: string;
  ruleCount: number;
  enabledCount: number;
  updatedAt: string | null;
  rules: AutomationRule[];
}

export interface UpdateAutomationRulesSummary {
  status: "updated" | "unchanged";
  ruleCount: number;
  enabledCount: number;
  eventId: string | null;
  rules: AutomationRule[];
}

export interface CreateParticipantSummary {
  status: "created" | "duplicate";
  participant: LocalParticipantSummary;
  eventId: string | null;
}

export interface CsvParticipantPreviewRow {
  rowNumber: number;
  displayName: string;
  normalizedGameName: string | null;
  status: "create" | "duplicateExisting" | "duplicateCsv" | "invalid";
  reason: string | null;
  existingParticipant: LocalParticipantSummary | null;
}

export interface CsvParticipantPreviewSummary {
  totalRows: number;
  creatableCount: number;
  duplicateCount: number;
  invalidCount: number;
  rows: CsvParticipantPreviewRow[];
}

export interface ImportParticipantCsvSummary {
  status: "imported" | "noChanges";
  importBatchId: string | null;
  createdCount: number;
  skippedCount: number;
  eventIds: string[];
  participants: LocalParticipantSummary[];
  preview: CsvParticipantPreviewSummary;
}

export interface RollbackParticipantCsvImportSummary {
  status: "rolledBack" | "blocked" | "alreadyRolledBack";
  importBatchId: string;
  removedCount: number;
  blockedParticipants: LocalParticipantSummary[];
  eventId: string | null;
}

export type IdentityPlatform = "twitch" | "youtube" | "manual" | "csv";

export interface IdentityLinkRequestSummary {
  id: string;
  projectId: string;
  participantId: string;
  participantDisplayName: string;
  platform: IdentityPlatform;
  stablePlatformId: string;
  displayName: string;
  normalizedGameName: string;
  status: "pending" | "approved" | "rejected";
  requestedAt: string;
  resolvedAt: string | null;
}

export interface RequestIdentityLinkSummary {
  status: "alreadyLinked" | "createdAndLinked" | "pendingReview" | "pendingExisting";
  participant: LocalParticipantSummary | null;
  request: IdentityLinkRequestSummary | null;
  identityId: string | null;
  eventIds: string[];
}

export interface ResolveIdentityLinkRequestSummary {
  status: "approved" | "rejected" | "alreadyResolved";
  participant: LocalParticipantSummary;
  request: IdentityLinkRequestSummary;
  identityId: string | null;
  eventId: string | null;
}

export interface ApplyChatCommandInput {
  platform: "twitch" | "youtube";
  stablePlatformId: string;
  displayName: string;
  commandKind: "register" | "join" | "leave";
  gameName: string | null;
  rawText: string;
  messageId: string;
  receivedAt: string;
}

export interface ApplyChatCommandSummary {
  status:
    | "registered"
    | "alreadyRegistered"
    | "pendingReview"
    | "joined"
    | "alreadyQueued"
    | "left"
    | "notQueued"
    | "notRegistered"
    | "participantBlocked";
  commandKind: ApplyChatCommandInput["commandKind"];
  participant: LocalParticipantSummary | null;
  queueEntry: LocalQueueEntrySummary | null;
  request: IdentityLinkRequestSummary | null;
  eventIds: string[];
}

export interface UpdateParticipantStatusSummary {
  status: "updated" | "unchanged";
  participant: LocalParticipantSummary;
  previousStatus: LocalParticipantSummary["status"];
  eventId: string | null;
}

export interface RenameParticipantSummary {
  status: "updated" | "unchanged" | "duplicate";
  participant: LocalParticipantSummary;
  previousDisplayName: string | null;
  previousNormalizedGameName: string | null;
  eventId: string | null;
}

export interface DeleteParticipantSummary {
  status: "deleted" | "archived" | "alreadyArchived";
  participant: LocalParticipantSummary | null;
  eventId: string | null;
  relatedActivityCount: number;
}

export type MatchResultType = "pending" | "win" | "draw" | "forfeit" | "voided";

export interface MatchSummary {
  id: string;
  projectId: string;
  seasonId: string | null;
  participantAId: string;
  participantADisplayName: string;
  participantBId: string;
  participantBDisplayName: string;
  winnerId: string | null;
  winnerDisplayName: string | null;
  resultType: MatchResultType;
  forfeitParticipantId: string | null;
  forfeitParticipantDisplayName: string | null;
  status: "pending" | "completed" | "voided";
  source: string;
  createdAt: string;
  updatedAt: string;
}

export interface RecordMatchResultSummary {
  status: "recorded" | "unchanged" | "undone";
  matchSummary: MatchSummary;
  previousWinnerId: string | null;
  previousStatus: MatchSummary["status"];
  previousResultType: MatchResultType;
  previousForfeitParticipantId: string | null;
  undoOfEventId: string | null;
  eventId: string | null;
}

export interface RecordMatchResultInput {
  resultType: MatchResultType;
  winnerId?: string | null;
  forfeitParticipantId?: string | null;
}

export interface ReplaceMatchParticipantSummary {
  matchSummary: MatchSummary;
  absentParticipantId: string;
  replacementParticipantId: string;
  eventId: string;
}

export type SecretNamespace = "twitch" | "youtube" | "obs" | "streamerbot" | "mixitup" | "sync";

/** Named UI surfaces the opt-in Local Asset Library can fill with a local file. See docs/assets-inventory.md. */
export type AssetLibrarySlotId =
  | "queue.waiting"
  | "draw.result"
  | "leaderboard.win"
  | "leaderboard.loss"
  | "chat.join"
  | "chat.leave"
  | "automation.placeholder";

export interface AssetLinkConfig {
  slotId: AssetLibrarySlotId;
  filePath: string;
}

export interface AssetLinkSummary {
  slotId: AssetLibrarySlotId;
  filePath: string;
  updatedAt: string;
}

export interface ProjectAssetLinksSummary {
  projectId: string;
  links: AssetLinkSummary[];
}

export interface UpdateAssetLinksSummary {
  status: "updated" | "unchanged";
  links: AssetLinkSummary[];
  eventId: string | null;
}

export interface ScannedAssetMatch {
  slotId: AssetLibrarySlotId;
  filePath: string;
}

export interface ObsConnectionSummary {
  connected: boolean;
  obsStudioVersion: string | null;
  obsWebSocketVersion: string | null;
  negotiatedRpcVersion: number | null;
  authenticated: boolean;
}

export interface OauthAuthorizationRequest {
  url: string;
  state: string;
  codeVerifier: string;
}

export interface PushLocalEventsSummary {
  pushedCount: number;
  acceptedCount: number;
}

export interface PullRemoteEventsSummary {
  receivedCount: number;
  appliedCount: number;
  recordedCount: number;
}

const webPreviewHealth: PersistenceHealth = {
  available: false,
  mode: "web-preview",
  schemaVersion: 0,
  latestSchemaVersion: 0,
  journalMode: "memory",
  projectCount: 0,
  seasonCount: 0,
  participantCount: 0,
  eventCount: 0
};

export const checkingPersistenceHealth: PersistenceHealth = {
  ...webPreviewHealth,
  mode: "checking",
  journalMode: "checking"
};

export async function readDatabaseHealth(): Promise<PersistenceHealth> {
  if (!isTauriRuntime()) {
    return webPreviewHealth;
  }

  try {
    const health = await invoke<Omit<PersistenceHealth, "available" | "mode">>("database_health");
    return {
      ...health,
      available: health.schemaVersion === health.latestSchemaVersion,
      mode: "tauri-sqlite"
    };
  } catch (error) {
    return {
      ...webPreviewHealth,
      mode: "tauri-sqlite",
      journalMode: "error",
      error: error instanceof Error ? error.message : String(error)
    };
  }
}

export async function seedLocalSampleProject(): Promise<SeedSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<SeedSummary>("seed_sample_project");
}

export async function listLocalProjects(): Promise<ProjectSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<ProjectSummary[]>("list_projects");
}

export async function listProjectParticipants(projectId: string): Promise<LocalParticipantSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<LocalParticipantSummary[]>("list_project_participants", { projectId });
}

export async function listProjectQueueEntries(
  projectId: string
): Promise<LocalQueueEntrySummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<LocalQueueEntrySummary[]>("list_project_queue_entries", { projectId });
}

export async function listProjectMatches(projectId: string): Promise<MatchSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<MatchSummary[]>("list_project_matches", { projectId });
}

export interface SeasonSummary {
  id: string;
  projectId: string;
  name: string;
  status: string;
  startsAt: string | null;
  endsAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export async function listProjectSeasons(projectId: string): Promise<SeasonSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<SeasonSummary[]>("list_project_seasons", { projectId });
}

export interface DuplicateSeasonSummary {
  status: "duplicated";
  seasonId: string;
  seasonName: string;
  eventId: string;
}

/**
 * Creates a new season carrying over only the source season's own
 * reusable configuration (registration rules, chat commands) — never its
 * matches or queue history. Leaderboard/normalization/automation settings
 * are already project-level and shared by every season, so there's
 * nothing else to copy.
 */
export async function duplicateSeason(
  projectId: string,
  sourceSeasonId: string,
  newSeasonName: string
): Promise<DuplicateSeasonSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<DuplicateSeasonSummary>("duplicate_season", {
    projectId,
    sourceSeasonId,
    newSeasonName
  });
}

/** Turns two drawn participants into a real `pending` match -- see
 * storage::create_match's doc comment for why this didn't exist before:
 * record_official_draw only ever recorded the draw as an audit
 * event/snapshot, with no draw-to-match linkage. */
export async function createMatch(
  projectId: string,
  participantAId: string,
  participantBId: string
): Promise<MatchSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<MatchSummary>("create_match", { projectId, participantAId, participantBId });
}

export async function recordMatchResult(
  projectId: string,
  matchId: string,
  input: RecordMatchResultInput
): Promise<RecordMatchResultSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<RecordMatchResultSummary>("record_match_result", {
    projectId,
    matchId,
    resultType: input.resultType,
    winnerId: input.winnerId ?? null,
    forfeitParticipantId: input.forfeitParticipantId ?? null
  });
}

export async function undoMatchResult(
  projectId: string,
  matchId: string
): Promise<RecordMatchResultSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<RecordMatchResultSummary>("undo_match_result", {
    projectId,
    matchId
  });
}

/**
 * UX-R13: swaps a no-show out of a still-pending match for a substitute
 * without touching the other participant or re-running the draw. See
 * storage::replace_match_participant for the validation (pending match
 * only, replacement must be an active participant not already on either
 * side) and the audit trail this writes.
 */
export async function replaceMatchParticipant(
  projectId: string,
  matchId: string,
  absentParticipantId: string,
  replacementParticipantId: string
): Promise<ReplaceMatchParticipantSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ReplaceMatchParticipantSummary>("replace_match_participant", {
    projectId,
    matchId,
    absentParticipantId,
    replacementParticipantId
  });
}

export async function recordOfficialDraw(
  projectId: string,
  audit: unknown
): Promise<RecordOfficialDrawSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<RecordOfficialDrawSummary>("record_official_draw", { projectId, audit });
}

export async function listOfficialDrawAudits(
  projectId: string,
  limit = 8
): Promise<OfficialDrawAuditSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<OfficialDrawAuditSummary[]>("list_official_draw_audits", { projectId, limit });
}

export async function getProjectNormalizationSettings(
  projectId: string
): Promise<GameNameNormalizationSettings | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<GameNameNormalizationSettings>("get_project_normalization_settings", { projectId });
}

export async function updateProjectNormalizationSettings(
  projectId: string,
  settings: GameNameNormalizationSettings
): Promise<UpdateNormalizationSettingsSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<UpdateNormalizationSettingsSummary>("update_project_normalization_settings", {
    projectId,
    settings
  });
}

export async function getProjectLeaderboardSettings(
  projectId: string
): Promise<LeaderboardSettings | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<LeaderboardSettings>("get_project_leaderboard_settings", { projectId });
}

export async function updateProjectLeaderboardSettings(
  projectId: string,
  settings: LeaderboardSettings
): Promise<UpdateLeaderboardSettingsSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<UpdateLeaderboardSettingsSummary>("update_project_leaderboard_settings", {
    projectId,
    settings
  });
}

export async function getProjectFeatureManifest(
  projectId: string
): Promise<ProjectFeatureManifest | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ProjectFeatureManifest>("get_project_feature_manifest", { projectId });
}

export async function updateProjectFeatureManifest(
  projectId: string,
  manifest: ProjectFeatureManifest
): Promise<UpdateFeatureManifestSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<UpdateFeatureManifestSummary>("update_project_feature_manifest", {
    projectId,
    manifest
  });
}

export async function getProjectAutomationRules(
  projectId: string
): Promise<ProjectAutomationRulesSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ProjectAutomationRulesSummary>("get_project_automation_rules", { projectId });
}

export async function updateProjectAutomationRules(
  projectId: string,
  rules: AutomationRule[]
): Promise<UpdateAutomationRulesSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<UpdateAutomationRulesSummary>("update_project_automation_rules", {
    projectId,
    rules
  });
}

export async function createManualParticipant(
  projectId: string,
  displayName: string
): Promise<CreateParticipantSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<CreateParticipantSummary>("create_manual_participant", { projectId, displayName });
}

export async function previewParticipantCsv(
  projectId: string,
  csvText: string
): Promise<CsvParticipantPreviewSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<CsvParticipantPreviewSummary>("preview_participant_csv", { projectId, csvText });
}

export async function importParticipantCsv(
  projectId: string,
  csvText: string
): Promise<ImportParticipantCsvSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ImportParticipantCsvSummary>("import_participant_csv", { projectId, csvText });
}

export async function rollbackParticipantCsvImport(
  projectId: string,
  importBatchId: string
): Promise<RollbackParticipantCsvImportSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<RollbackParticipantCsvImportSummary>("rollback_participant_csv_import", {
    projectId,
    importBatchId
  });
}

export async function requestIdentityLink(
  projectId: string,
  platform: IdentityPlatform,
  stablePlatformId: string,
  displayName: string
): Promise<RequestIdentityLinkSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<RequestIdentityLinkSummary>("request_identity_link", {
    projectId,
    platform,
    stablePlatformId,
    displayName
  });
}

export async function listIdentityLinkRequests(
  projectId: string
): Promise<IdentityLinkRequestSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<IdentityLinkRequestSummary[]>("list_identity_link_requests", { projectId });
}

export async function resolveIdentityLinkRequest(
  projectId: string,
  requestId: string,
  decision: "approve" | "reject"
): Promise<ResolveIdentityLinkRequestSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ResolveIdentityLinkRequestSummary>("resolve_identity_link_request", {
    projectId,
    requestId,
    decision
  });
}

export async function applyChatCommand(
  projectId: string,
  input: ApplyChatCommandInput
): Promise<ApplyChatCommandSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ApplyChatCommandSummary>("apply_chat_command", {
    projectId,
    platform: input.platform,
    stablePlatformId: input.stablePlatformId,
    displayName: input.displayName,
    commandKind: input.commandKind,
    gameName: input.gameName,
    rawText: input.rawText,
    messageId: input.messageId,
    receivedAt: input.receivedAt
  });
}

export async function updateParticipantStatus(
  projectId: string,
  participantId: string,
  status: LocalParticipantSummary["status"]
): Promise<UpdateParticipantStatusSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<UpdateParticipantStatusSummary>("update_participant_status", {
    projectId,
    participantId,
    status
  });
}

export type BanScope = "project" | "season";

/** UX-R10: a single ban record -- "project" mirrors the existing global
 * `participants.status = 'banned'`; "season" is scoped to one season only
 * and does not touch the global status. See docs/ux-corrective-roadmap.md
 * UX-R10 for why season-scope bans don't yet affect draw eligibility. */
export interface BanEventSummary {
  id: string;
  projectId: string;
  participantId: string;
  seasonId: string | null;
  scope: BanScope;
  reason: string | null;
  createdAt: string;
  actorId: string;
  installationId: string;
  liftedAt: string | null;
}

export interface BanParticipantSummary {
  status: "banned";
  participant: LocalParticipantSummary;
  banEvent: BanEventSummary;
}

export interface LiftParticipantBanSummary {
  status: "lifted";
  participant: LocalParticipantSummary;
  banEvent: BanEventSummary;
}

export async function banParticipant(
  projectId: string,
  participantId: string,
  scope: BanScope,
  seasonId: string | null,
  reason: string | null
): Promise<BanParticipantSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<BanParticipantSummary>("ban_participant", {
    projectId,
    participantId,
    scope,
    seasonId,
    reason
  });
}

export async function liftParticipantBan(
  projectId: string,
  banEventId: string
): Promise<LiftParticipantBanSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<LiftParticipantBanSummary>("lift_participant_ban", {
    projectId,
    banEventId
  });
}

export async function listParticipantBans(
  projectId: string,
  participantId: string
): Promise<BanEventSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<BanEventSummary[]>("list_participant_bans", { projectId, participantId });
}

export async function listActiveProjectBanEvents(projectId: string): Promise<BanEventSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<BanEventSummary[]>("list_active_project_ban_events", { projectId });
}

export interface JoinParticipantQueueSummary {
  status: "joined" | "alreadyQueued" | "participantBlocked";
  participant: LocalParticipantSummary;
  queueEntry: LocalQueueEntrySummary | null;
}

/** One-click "Join" action in the Participants table -- the organizer's
 * manual equivalent of the participant typing !join in chat, for
 * participants with no linked chat identity (manual/CSV entries). */
export async function joinParticipantToQueue(
  projectId: string,
  participantId: string
): Promise<JoinParticipantQueueSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<JoinParticipantQueueSummary>("join_participant_to_queue", {
    projectId,
    participantId
  });
}

export interface ParticipantSuspensionSummary {
  id: string;
  projectId: string;
  participantId: string;
  penaltyPoints: number;
  createdAt: string;
  actorId: string;
  installationId: string;
  liftedAt: string | null;
}

export interface SuspendParticipantSummary {
  status: "suspended";
  participant: LocalParticipantSummary;
  suspension: ParticipantSuspensionSummary;
}

/** "Suspendu pendant 1 tour" (optionally with a point penalty). See
 * storage::suspend_participant's doc comment for why "1 round" has no
 * stored duration -- it's lifted by liftAllActiveSuspensions the moment
 * the duel workflow performs its next player draw. */
export async function suspendParticipant(
  projectId: string,
  participantId: string,
  penaltyPoints: number
): Promise<SuspendParticipantSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<SuspendParticipantSummary>("suspend_participant", {
    projectId,
    participantId,
    penaltyPoints
  });
}

export async function liftAllActiveSuspensions(
  projectId: string
): Promise<LocalParticipantSummary[] | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<LocalParticipantSummary[]>("lift_all_active_suspensions", { projectId });
}

/** The organizer's own catalog of duel rule variants -- see
 * storage::create_duel_rule's doc comment for why this app never
 * invents rule names itself. */
export interface DuelRuleSummary {
  id: string;
  projectId: string;
  name: string;
  description: string | null;
  createdAt: string;
  updatedAt: string;
}

export async function createDuelRule(
  projectId: string,
  name: string,
  description: string | null
): Promise<DuelRuleSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<DuelRuleSummary>("create_duel_rule", { projectId, name, description });
}

export async function listProjectDuelRules(projectId: string): Promise<DuelRuleSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<DuelRuleSummary[]>("list_project_duel_rules", { projectId });
}

export async function deleteDuelRule(projectId: string, ruleId: string): Promise<boolean> {
  if (!isTauriRuntime()) {
    return false;
  }

  await invoke("delete_duel_rule", { projectId, ruleId });
  return true;
}

// UX-R11: which tool this installation expects to receive chat/queue
// commands from -- PoolAuPot's own direct reading, or an external
// automation tool relaying commands through the local HTTP API
// (see src-tauri/src/local_api.rs). Local-only, never synced.
export type AcquisitionMode = "direct" | "streamerbot" | "mixitup";

export async function getInstallationAcquisitionMode(): Promise<AcquisitionMode | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<AcquisitionMode>("get_installation_acquisition_mode");
}

export async function setInstallationAcquisitionMode(
  mode: AcquisitionMode
): Promise<AcquisitionMode | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<AcquisitionMode>("set_installation_acquisition_mode", { mode });
}

export interface LocalApiCommandEvent {
  endpoint: string;
  payload: unknown;
}

/** Subscribes to the local HTTP API's activity notifications (UX-R11) --
 * a live signal that an external tool just called in, shown in the
 * Control Room. Returns an unsubscribe function; a no-op outside Tauri. */
export async function listenForLocalApiCommands(
  callback: (event: LocalApiCommandEvent) => void
): Promise<() => void> {
  if (!isTauriRuntime()) {
    return () => {};
  }

  return listen<LocalApiCommandEvent>("local-api://command", (event) => callback(event.payload));
}

/**
 * UX-R13 PANIC control: toggles the flag the local HTTP API checks on
 * every mutating request (queue open/close, results) -- external tools get
 * an honest 503 while paused, but read-only endpoints keep working and the
 * desktop app itself is completely unaffected. Purely in-memory on the
 * Rust side, so there's nothing to lose: "Reprendre" just flips it back.
 */
export async function activatePanicMode(): Promise<boolean> {
  if (!isTauriRuntime()) {
    return false;
  }

  await invoke("activate_panic_mode");
  return true;
}

export async function deactivatePanicMode(): Promise<boolean> {
  if (!isTauriRuntime()) {
    return false;
  }

  await invoke("deactivate_panic_mode");
  return true;
}

export async function getPanicMode(): Promise<boolean | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<boolean>("get_panic_mode");
}

export async function renameParticipant(
  projectId: string,
  participantId: string,
  displayName: string
): Promise<RenameParticipantSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<RenameParticipantSummary>("rename_participant", {
    projectId,
    participantId,
    displayName
  });
}

export async function deleteOrArchiveParticipant(
  projectId: string,
  participantId: string
): Promise<DeleteParticipantSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<DeleteParticipantSummary>("delete_or_archive_participant", {
    projectId,
    participantId
  });
}

export async function exportLocalProject(projectId: string): Promise<ExportSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ExportSummary>("export_project_to_app_data", { projectId });
}

export async function exportOfficialDrawAudit(
  projectId: string,
  snapshotId: string
): Promise<ExportOfficialDrawAuditSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ExportOfficialDrawAuditSummary>("export_official_draw_audit_to_app_data", {
    projectId,
    snapshotId
  });
}

export async function listLocalExports(): Promise<LocalExportSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<LocalExportSummary[]>("list_project_exports");
}

export async function listLocalOfficialDrawAuditExports(): Promise<LocalExportSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<LocalExportSummary[]>("list_official_draw_audit_exports");
}

export async function readOfficialDrawAuditExport(
  fileName: string
): Promise<ReadOfficialDrawAuditExportSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ReadOfficialDrawAuditExportSummary>(
    "read_official_draw_audit_export_from_app_data",
    { fileName }
  );
}

export async function importLocalExport(fileName: string): Promise<ImportSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ImportSummary>("import_project_export_from_app_data", { fileName });
}

export async function getProjectAssetLinks(
  projectId: string
): Promise<ProjectAssetLinksSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ProjectAssetLinksSummary>("get_project_asset_links", { projectId });
}

export async function updateProjectAssetLinks(
  projectId: string,
  links: AssetLinkConfig[]
): Promise<UpdateAssetLinksSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<UpdateAssetLinksSummary>("update_project_asset_links", { projectId, links });
}

export interface ExportTemplateSummary {
  projectId: string;
  templateName: string;
  path: string;
  bytes: number;
  exportedAt: string;
}

/**
 * Exports reusable structure/config only (leaderboard settings,
 * normalization rules, automation rules, the primary season's
 * registration/chat commands) — never participants, matches, or other
 * history, and never asset links (local file paths, not portable across
 * installations).
 */
export async function exportProjectTemplate(
  projectId: string
): Promise<ExportTemplateSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ExportTemplateSummary>("export_project_template_to_app_data", { projectId });
}

export async function listLocalProjectTemplates(): Promise<LocalExportSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<LocalExportSummary[]>("list_project_templates");
}

export interface CreateProjectSummary {
  projectId: string;
  projectName: string;
  seasonId: string;
  eventId: string;
}

/** Creates a brand-new, empty project (name + one active season, no history) -- the primitive the creation wizard (UX-R3) uses. */
export async function createProject(
  projectName: string,
  seasonName: string
): Promise<CreateProjectSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<CreateProjectSummary>("create_project", { projectName, seasonName });
}

export interface ImportTemplateSummary {
  status: "created";
  projectId: string;
  projectName: string;
  seasonId: string;
  automationRuleCount: number;
  eventId: string;
}

/**
 * Creates a brand new, independent project from a template file. Unlike
 * importing a full project export, this always creates a new project —
 * running the same template twice produces two separate projects, never
 * an "already present" no-op.
 */
export async function importLocalProjectTemplate(
  fileName: string,
  newProjectName: string
): Promise<ImportTemplateSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ImportTemplateSummary>("import_project_template_from_app_data", {
    fileName,
    newProjectName
  });
}

/**
 * Scans a local folder (non-recursive) for image files whose name matches a
 * known asset slot (`<slot-id>.png|gif|webp`). Never copies or reads file
 * contents.
 */
export async function scanLocalAssetFolder(root: string): Promise<ScannedAssetMatch[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<ScannedAssetMatch[]>("scan_local_asset_folder", { root });
}

/**
 * Grants the webview's asset protocol (`convertFileSrc`) read access to a
 * folder so its files can actually be rendered as <img> sources. This grant
 * is in-memory only and does not survive an app restart — call this for
 * every folder backing a saved asset link on load, not just when a folder
 * is first chosen.
 */
export async function allowAssetFolder(path: string): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }

  await invoke("allow_asset_folder", { path });
}

/**
 * Connects to the obs-websocket v5 server using the host/port/password
 * already stored under the "obs" secret namespace, completes the
 * Hello/Identify/Identified handshake, and disconnects. Throws if the
 * connection or authentication fails — callers should catch and surface
 * the error message.
 */
export async function checkObsConnection(): Promise<ObsConnectionSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ObsConnectionSummary>("check_obs_connection");
}

/**
 * UX-R12: lists every real OBS scene and, for each, its sources, using the
 * same "obs" secret namespace as checkObsConnection. Returns null in
 * web-preview (no Tauri backend to reach OBS through) -- callers should
 * fall back to the local demo catalog rather than pretend a live one was
 * fetched. Throws (like checkObsConnection) if OBS is unreachable or
 * rejects a request, so callers can surface the real error.
 */
export async function fetchObsSceneCatalog(): Promise<ObsSceneCatalogEntry[] | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ObsSceneCatalogEntry[]>("fetch_obs_scene_catalog");
}

/**
 * Builds an OAuth 2.0 Authorization Code + PKCE authorization-request URL.
 * Generic on purpose — this app never embeds a Twitch or Google client
 * secret, so the caller supplies the provider's authorize endpoint, the
 * organizer's own client id (from storeIntegrationSecret), a
 * poolaupot://... redirect URI registered as a deep link, and the minimal
 * scopes needed. Not yet called from any UI — the live Twitch/YouTube
 * adapters that will use it haven't been built.
 */
export async function buildOauthAuthorizationRequest(
  authorizeEndpoint: string,
  clientId: string,
  redirectUri: string,
  scopes: string[]
): Promise<OauthAuthorizationRequest | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<OauthAuthorizationRequest>("build_oauth_authorization_request", {
    authorizeEndpoint,
    clientId,
    redirectUri,
    scopes
  });
}

/**
 * Redeems a single-use invitation code against a self-hosted sync server
 * (see sync-server/) and stores the resulting project-scoped access token
 * locally via the OS credential store, alongside the server URL. Throws on
 * an invalid/already-used code or an unreachable server.
 */
export async function joinSyncServer(
  projectId: string,
  baseUrl: string,
  inviteCode: string,
  label: string
): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }

  await invoke("join_sync_server", { projectId, baseUrl, inviteCode, label });
}

export type SyncMode = "manual" | "automatic" | "realtime";

/**
 * `"manual"` (the default): sync only happens when the organizer clicks
 * Pousser/Récupérer. `"automatic"`/`"realtime"`: `SyncPanel` runs a
 * periodic push+pull loop while the app is open, at a slower or faster
 * cadence respectively. `"realtime"` is an honest name for "poll
 * frequently" here, not a claim of server-pushed notifications — see
 * `docs/roadmap.md` Stage C. This setting is per-installation in effect
 * even though it's stored per-project: it is never synced to or from
 * other installations.
 */
export async function getProjectSyncMode(projectId: string): Promise<SyncMode | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<SyncMode>("get_project_sync_mode", { projectId });
}

export interface UpdateSyncModeSummary {
  status: "updated" | "unchanged";
  syncMode: SyncMode;
  eventId: string | null;
}

export async function updateProjectSyncMode(
  projectId: string,
  syncMode: SyncMode
): Promise<UpdateSyncModeSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<UpdateSyncModeSummary>("update_project_sync_mode", { projectId, syncMode });
}

/**
 * Pushes every not-yet-synced local domain event for a project to the
 * configured sync server. One-way (local -> server) only — nothing pulls
 * events back down or applies them to local state yet.
 */
export async function pushLocalEvents(projectId: string): Promise<PushLocalEventsSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<PushLocalEventsSummary>("push_local_events", { projectId });
}

/**
 * Pulls every event newer than this installation's saved cursor from the
 * configured sync server and applies it locally. Only `participant.registered`
 * has a read-model projector today (see `apply_remote_events` in
 * `src-tauri/src/storage.rs`) — other event types are still recorded for
 * audit completeness but won't yet be reflected elsewhere in the UI.
 */
export async function pullRemoteEvents(projectId: string): Promise<PullRemoteEventsSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<PullRemoteEventsSummary>("pull_remote_events", { projectId });
}

export interface SyncConflictSummary {
  id: string;
  projectId: string;
  entityKey: string;
  localEventId: string;
  localEventType: string;
  localPayload: unknown;
  remoteEventId: string;
  remoteEventType: string;
  remotePayload: unknown;
  remoteInstallationId: string;
  detectedAt: string;
  status: string;
}

/**
 * Lists conflicts `pullRemoteEvents` queued instead of overwriting an
 * unsynced local change with a concurrent remote one -- see
 * `apply_remote_events`'s conflict detection in `src-tauri/src/storage.rs`.
 */
export async function listPendingSyncConflicts(projectId: string): Promise<SyncConflictSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<SyncConflictSummary[]>("list_pending_sync_conflicts", { projectId });
}

export interface ResolveSyncConflictSummary {
  status: "resolved";
  conflictId: string;
  resolution: "keepLocal" | "keepRemote";
  eventId: string;
}

/**
 * Resolves a pending conflict: `"keepLocal"` does nothing (the remote
 * change was never applied), `"keepRemote"` applies it now.
 */
export async function resolveSyncConflict(
  projectId: string,
  conflictId: string,
  resolution: "keepLocal" | "keepRemote"
): Promise<ResolveSyncConflictSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<ResolveSyncConflictSummary>("resolve_sync_conflict", {
    projectId,
    conflictId,
    resolution
  });
}

export interface PresenceEntry {
  label: string;
  lastSeenAt: string | null;
}

/**
 * Signals to the sync server that this installation is currently active.
 * Deliberately independent of sync mode / push / pull -- an organizer on
 * "manual" sync should still be able to show up as present while the app
 * is open. A no-op in web-preview mode.
 */
export async function sendSyncPresenceHeartbeat(projectId: string): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }

  await invoke("send_sync_presence_heartbeat", { projectId });
}

/** Lists which installations joined to this project have sent a presence heartbeat, and when. */
export async function listSyncPresence(projectId: string): Promise<PresenceEntry[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<PresenceEntry[]>("list_sync_presence", { projectId });
}

/**
 * Waits for a single push-notification from the sync server's SSE stream
 * for this project, resolving as soon as it arrives (see
 * `sync::wait_for_next_event_notification` in `src-tauri/src/sync.rs`).
 * Rejects if the connection fails or closes -- the caller (SyncPanel's
 * realtime-mode listener) is expected to back off briefly and call this
 * again, rather than this function retrying internally. A no-op in
 * web-preview mode, matching every other sync wrapper here; in practice
 * this is only ever called from an isTauriRuntime()-gated effect.
 */
export async function waitForSyncNotification(projectId: string): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }

  await invoke("wait_for_sync_notification", { projectId });
}

/** Allow-listed leaderboard row for the public view (Stage D) -- deliberately excludes participantId and anything else not needed to render a public leaderboard. */
export interface PublicLeaderboardRow {
  displayName: string;
  played: number;
  wins: number;
  draws: number;
  losses: number;
  points: number;
  winRate: number;
}

export interface PublicSnapshot {
  projectName: string;
  generatedAt: string;
  leaderboard: PublicLeaderboardRow[];
}

/**
 * Publishes a project's public view snapshot to the configured sync
 * server, overwriting whatever was published before. Requires a sync
 * server to already be configured (`joinSyncServer`). Returns the
 * shareable, unauthenticated URL on success.
 */
export async function publishPublicSnapshot(
  projectId: string,
  snapshot: PublicSnapshot
): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<string>("publish_public_snapshot", { projectId, snapshot });
}

/**
 * Stores a secret (OAuth token, WebSocket password, ...) in the OS-native
 * credential store (Windows Credential Manager / macOS Keychain / Linux
 * Secret Service). The value never touches SQLite, project exports, or logs.
 * A no-op in web-preview mode.
 */
export async function storeIntegrationSecret(
  namespace: SecretNamespace,
  key: string,
  value: string
): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }

  await invoke("store_integration_secret", { namespace, key, value });
}

/** Returns `null` when no secret has been stored for this namespace/key. */
export async function readIntegrationSecret(
  namespace: SecretNamespace,
  key: string
): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<string | null>("read_integration_secret", { namespace, key });
}

export async function deleteIntegrationSecret(
  namespace: SecretNamespace,
  key: string
): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }

  await invoke("delete_integration_secret", { namespace, key });
}

export interface DiagnosticsIntegrationState {
  namespace: string;
  configured: boolean;
}

export interface DiagnosticsBundle {
  generatedAt: string;
  appVersion: string;
  platform: string;
  arch: string;
  schemaVersion: number;
  latestSchemaVersion: number;
  projectCount: number;
  seasonCount: number;
  participantCount: number;
  eventCount: number;
  integrations: DiagnosticsIntegrationState[];
}

/**
 * A support-shareable snapshot of app/database state. Never includes a
 * secret value, token, or local filesystem path by construction (see
 * `docs/security.md` -> "Logs and Diagnostics") -- only version info,
 * non-sensitive database counts and a configured/not-configured flag per
 * integration. Does not write anything to disk; see
 * `exportDiagnosticsBundle` for that.
 */
export async function getDiagnosticsBundle(): Promise<DiagnosticsBundle | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<DiagnosticsBundle>("get_diagnostics_bundle");
}

/** Writes the diagnostics bundle to a timestamped file under the app's local data directory, for sharing with support. */
export async function exportDiagnosticsBundle(): Promise<LocalExportSummary | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  return invoke<LocalExportSummary>("export_diagnostics_bundle_to_app_data");
}

export async function listDiagnosticsBundles(): Promise<LocalExportSummary[]> {
  if (!isTauriRuntime()) {
    return [];
  }

  return invoke<LocalExportSummary[]>("list_diagnostics_bundles");
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}
