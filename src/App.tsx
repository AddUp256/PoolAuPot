import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Activity,
  AlertTriangle,
  Cable,
  CheckCircle2,
  ClipboardList,
  Database,
  Dice5,
  Download,
  Eye,
  GitBranch,
  Image as ImageIcon,
  Info,
  KeyRound,
  LayoutGrid,
  Link2,
  LogIn,
  MessageSquare,
  MinusCircle,
  Pause,
  Play,
  Plus,
  RefreshCw,
  Save,
  Settings,
  ShieldOff,
  Shuffle,
  Siren,
  Trash2,
  Trophy,
  Undo2,
  Upload,
  UserCog,
  UserPlus,
  Users,
  Wifi,
  WifiOff,
  Wrench,
  XCircle
} from "lucide-react";
import { buildSampleProject } from "./data/sampleProject";
import {
  previewDraw,
  runStructuredWeightedDraw,
  runWeightedDraw,
  type DrawAudit,
  type DrawConfig,
  type DrawPreview,
  type ParticipationHistoryEntry,
  type StructuredDrawPlan
} from "./domain/drawEngine";
import {
  summarizeDrawAuditReplay,
  type DrawAuditReplaySummary
} from "./domain/drawAuditReplay";
import { drawEventTypeForRun, type DrawMode } from "./domain/drawEvents";
import { createEntropySeed, createSeededRandom } from "./domain/random";
import {
  abandonDuel,
  completeDuelWithWinner,
  confirmDuelPlayers,
  confirmDuelRule,
  deriveDuelPhase,
  initialDuelWorkflowState,
  pickRandomRule,
  setNextDuelRule,
  type DuelRule,
  type DuelWorkflowState
} from "./domain/duelWorkflow";
import { rollDiceExpression, type DiceModifier, type DiceRollAudit } from "./domain/dice";
import {
  computeLeaderboard,
  defaultLeaderboardRules,
  normalizeTieBreakers,
  type LeaderboardRow,
  type MatchResult
} from "./domain/leaderboard";
import type { DomainEvent } from "./domain/events";
import type { Participant } from "./domain/participants";
import {
  isActionableChatCommand,
  parseChatCommand,
  type ChatCommandKind,
  type ChatPlatform,
  type ParsedChatCommand
} from "./domain/chatCommands";
import {
  defaultChatIntegrationPermissions,
  evaluateChatIntegrations,
  type ChatIntegrationHealth,
  type ChatIntegrationState
} from "./domain/chatIntegrations";
import {
  buildAutomationRunEffects,
  createAutomationDispatchBatch,
  createAutomationRun,
  decideAutomationRunStep,
  prepareAutomationDispatchPlan,
  prepareAutomationExecutionPlan,
  validateAutomationRules,
  type AutomationCatalog,
  type AutomationDispatchAdapter,
  type AutomationDispatchAvailability,
  type AutomationDispatchBatch,
  type AutomationDispatchPlan,
  type AutomationExecutionPlan,
  type AutomationRun,
  type AutomationRunDecision,
  type AutomationRunEffect,
  type AutomationRule,
  type AutomationTrigger,
  type AutomationValidationIssue,
  type AutomationValidationSummary
} from "./domain/automation";
import {
  mergeObsCatalogIntoAutomationCatalog,
  summarizeObsCatalogHealth,
  type ObsCatalogConnection,
  type ObsCatalogHealth,
  type ObsCatalogSnapshot
} from "./domain/obsCatalog";
import {
  buildAutomationReadinessReport,
  type AutomationReadinessCheck,
  type AutomationReadinessReport
} from "./domain/automationReadiness";
import {
  buildProjectReadinessReport,
  type ProjectReadinessCheck,
  type ProjectReadinessReport
} from "./domain/projectReadiness";
import {
  deriveControlRoomState,
  type ControlRoomPrimaryAction,
  type ControlRoomStateDerivation
} from "./domain/controlRoomState";
import { humanizeStorageError } from "./domain/errorMessages";
import { deduceInitialFeatureManifest } from "./domain/featureManifestMigration";
import { sampleAutomationCatalog, sampleAutomationRules } from "./data/sampleAutomations";
import { buildMockChatMessage, mockChatScenarios } from "./infrastructure/mockChatAdapter";
import { buildMockObsCatalogSnapshot } from "./infrastructure/mockObsAdapter";
import {
  activatePanicMode,
  allowAssetFolder,
  applyChatCommand,
  checkObsConnection,
  checkingPersistenceHealth,
  createDuelRule,
  createManualParticipant,
  createMatch,
  createProject,
  deactivatePanicMode,
  deleteDuelRule,
  deleteIntegrationSecret,
  deleteOrArchiveParticipant,
  exportDiagnosticsBundle,
  exportLocalProject,
  exportOfficialDrawAudit,
  exportProjectTemplate,
  fetchObsSceneCatalog,
  importLocalProjectTemplate,
  listLocalProjectTemplates,
  getDiagnosticsBundle,
  getPanicMode,
  getProjectAssetLinks,
  banParticipant,
  getInstallationAcquisitionMode,
  getProjectAutomationRules,
  getProjectLeaderboardSettings,
  getProjectNormalizationSettings,
  importParticipantCsv,
  importLocalExport,
  isTauriRuntime,
  joinParticipantToQueue,
  joinSyncServer,
  getProjectSyncMode,
  updateProjectSyncMode,
  liftAllActiveSuspensions,
  liftParticipantBan,
  listActiveProjectBanEvents,
  listenForLocalApiCommands,
  listIdentityLinkRequests,
  listLocalExports,
  listLocalOfficialDrawAuditExports,
  listOfficialDrawAudits,
  listProjectDuelRules,
  listProjectMatches,
  listProjectQueueEntries,
  listProjectParticipants,
  listProjectSeasons,
  listLocalProjects,
  duplicateSeason,
  getProjectFeatureManifest,
  previewParticipantCsv,
  readIntegrationSecret,
  setInstallationAcquisitionMode,
  readOfficialDrawAuditExport,
  renameParticipant,
  readDatabaseHealth,
  recordMatchResult,
  recordOfficialDraw,
  replaceMatchParticipant,
  pullRemoteEvents,
  listPendingSyncConflicts,
  resolveSyncConflict,
  publishPublicSnapshot,
  sendSyncPresenceHeartbeat,
  listSyncPresence,
  waitForSyncNotification,
  requestIdentityLink,
  resolveIdentityLinkRequest,
  pushLocalEvents,
  rollbackParticipantCsvImport,
  scanLocalAssetFolder,
  seedLocalSampleProject,
  storeIntegrationSecret,
  suspendParticipant,
  undoMatchResult,
  updateProjectAssetLinks,
  updateProjectAutomationRules,
  updateProjectFeatureManifest,
  updateProjectLeaderboardSettings,
  updateProjectNormalizationSettings,
  updateParticipantStatus,
  type AcquisitionMode,
  type AssetLibrarySlotId,
  type AssetLinkConfig,
  type ApplyChatCommandSummary,
  type BanEventSummary,
  type BanScope,
  type CsvParticipantPreviewRow,
  type CsvParticipantPreviewSummary,
  type DiagnosticsBundle,
  type DrawFeatures,
  type DuelRuleSummary,
  type ExternalAutomationFeatures,
  type ExportOfficialDrawAuditSummary,
  type ExportSummary,
  type ExportTemplateSummary,
  type ImportTemplateSummary,
  type GameNameNormalizationSettings,
  type IdentityLinkRequestSummary,
  type IdentityPlatform,
  type ImportParticipantCsvSummary,
  type ImportSummary,
  type LeaderboardSettings,
  type LeaderboardTieBreaker,
  type LocalApiCommandEvent,
  type LocalExportSummary,
  type LocalParticipantSummary,
  type LocalQueueEntrySummary,
  type MatchResultType,
  type MatchSummary,
  type OfficialDrawAuditSummary,
  type PersistenceHealth,
  type ProjectAutomationRulesSummary,
  type ProjectFeatureManifest,
  type ProjectSummary,
  type ObsConnectionSummary,
  type PresenceEntry,
  type PublicSnapshot,
  type PullRemoteEventsSummary,
  type RegistrationFeatures,
  type ReplaceMatchParticipantSummary,
  type SyncConflictSummary,
  type SyncMode,
  type PushLocalEventsSummary,
  type ReadOfficialDrawAuditExportSummary,
  type SecretNamespace,
  type SeedSummary,
  type SeasonSummary,
  type DuplicateSeasonSummary,
  type UpdateAutomationRulesSummary
} from "./infrastructure/localPersistence";

type SetupType = "leaderboard" | "bracket" | "matchmaking" | "advanced";
type SourceKey = "manual" | "csv" | "twitch" | "youtube";
type DrawStructureMode = "single" | "structured";
type DrawNoteTone = "info" | "success" | "warning" | "danger";

interface DrawPersistenceNote {
  tone: DrawNoteTone;
  message: string;
  // UX-R9: the raw technical error text (see src/domain/errorMessages.ts),
  // kept only for an optional "Afficher le diagnostic" reveal -- never
  // shown by default.
  detail?: string;
}

interface StructuredDrawBlockView {
  id: string;
  label: string;
  selectedNames: string[];
}

type ReplaySource = "sqlite" | "file";

interface OfficialDrawReplayItem extends OfficialDrawAuditSummary {
  source: ReplaySource;
  replay: DrawAuditReplaySummary | null;
  selectedNames: string[];
  fileName?: string;
  path?: string;
  exportedAt?: string;
}

const sourceLabels: Record<SourceKey, string> = {
  manual: "Manuel",
  csv: "CSV",
  twitch: "Twitch",
  youtube: "YouTube"
};

const registrationFeatureLabels: Record<keyof RegistrationFeatures, string> = {
  manual: "Manuel",
  csv: "CSV",
  twitch: "Twitch",
  youtube: "YouTube"
};

const externalAutomationFeatureLabels: Record<keyof ExternalAutomationFeatures, string> = {
  streamerBot: "Streamer.bot",
  mixItUp: "Mix It Up"
};

// Requested after launch: each Control Room panel can be viewed on its
// own, hiding the others, instead of only ever seeing the whole
// multi-column dashboard at once.
type ControlRoomPanelId =
  | "draw"
  | "duel"
  | "participants"
  | "matches"
  | "chat"
  | "automation"
  | "leaderboard"
  | "audit";
type ControlRoomFocus = "overview" | ControlRoomPanelId;

const controlRoomPanelLabels: Record<ControlRoomPanelId, string> = {
  draw: "Tirages",
  duel: "Duel",
  participants: "Participants",
  matches: "Matchs",
  chat: "Chat",
  automation: "Automation",
  leaderboard: "Classement",
  audit: "Audit"
};

const setupLabels: Record<SetupType, string> = {
  leaderboard: "Leaderboard ouvert",
  bracket: "Bracket",
  matchmaking: "Matchmaking",
  advanced: "Avancé"
};

const participantStatusLabels: Record<LocalParticipantSummary["status"], string> = {
  active: "Actif",
  deregistered: "Désinscrit",
  banned: "Banni",
  archived: "Archivé",
  suspended: "Suspendu"
};

const csvParticipantStatusLabels: Record<CsvParticipantPreviewRow["status"], string> = {
  create: "Créer",
  duplicateExisting: "Existe",
  duplicateCsv: "Doublon CSV",
  invalid: "Invalide"
};

const identityPlatformLabels: Record<IdentityPlatform, string> = {
  twitch: "Twitch",
  youtube: "YouTube",
  manual: "Manuel",
  csv: "CSV"
};

const drawModeLabels: Record<DrawMode, string> = {
  test: "Test",
  official: "Officiel"
};

const structuredDrawPlans: StructuredDrawPlan[] = [
  {
    id: "main-plus-backup",
    label: "Principal + remplaçant",
    blocks: [
      { id: "main", label: "Table principale", selectedCount: 2 },
      { id: "backup", label: "Remplaçant", selectedCount: 1 }
    ]
  },
  {
    id: "feature-plus-bonus",
    label: "Feature + bonus",
    blocks: [
      { id: "feature", label: "Feature match", selectedCount: 2 },
      { id: "bonus", label: "Bonus stream", selectedCount: 1 }
    ]
  },
  {
    id: "podium",
    label: "Podium",
    blocks: [
      { id: "first", label: "Premier choix", selectedCount: 1 },
      { id: "second", label: "Deuxième choix", selectedCount: 1 },
      { id: "third", label: "Troisième choix", selectedCount: 1 }
    ]
  }
];

const diceExpressionPresets = ["2d6+1", "4d6kh3", "2d20kh1", "6d6>=5", "1d6!+2"];

const eventTypeLabels: Partial<Record<DomainEvent["type"], string>> = {
  "project.created": "Projet créé",
  "participant.registered": "Participant inscrit",
  "participation.opened": "Participation ouverte",
  "participation.joined": "File rejointe",
  "participation.left": "File quittée",
  "draw.tested": "Tirage test",
  "draw.completed": "Tirage officiel",
  "draw.blocked": "Tirage bloqué",
  "dice.rolled": "Dés lancés",
  "match.result.recorded": "Résultat enregistré",
  "sync.conflict.detected": "Conflit détecté"
};

const defaultNormalizationSettings: GameNameNormalizationSettings = {
  caseSensitive: false,
  trimWhitespace: true,
  unicode: "NFKC",
  ignoredSeparators: []
};

const leaderboardTieBreakerLabels: Record<LeaderboardTieBreaker, string> = {
  points: "Points",
  wins: "Victoires",
  winRate: "Taux",
  played: "Joués",
  draws: "Nuls",
  losses: "Défaites",
  name: "Nom"
};

const leaderboardTieBreakerOptions: LeaderboardTieBreaker[] = [
  "points",
  "wins",
  "winRate",
  "played",
  "draws",
  "losses",
  "name"
];

const defaultLeaderboardSettings: LeaderboardSettings = {
  tieBreakers: defaultLeaderboardRules.tieBreakers
};

// Mirrors src-tauri/src/storage.rs default_feature_manifest(): everything
// on. Used before the real manifest has loaded (or outside a Tauri
// runtime), so nothing is hidden until we actually know what a project
// wants hidden -- an unconfigured/legacy project should keep behaving
// exactly like the app did before the Feature Manifest existed.
const defaultFeatureManifest: ProjectFeatureManifest = {
  schemaVersion: 1,
  configuredAt: null,
  seasons: true,
  publicLeaderboard: true,
  registration: { manual: true, csv: true, twitch: true, youtube: true },
  queue: true,
  draw: {
    weighted: true,
    weightedStructured: true,
    bracket: true,
    swiss: true,
    roundRobin: true,
    doubleRoundRobin: true,
    singleElimination: true,
    doubleElimination: true,
    pools: true,
    seeding: true,
    teams: true,
    draft: true
  },
  allowDrawSystemSwitch: true,
  secondaryDraws: true,
  chainedDraws: true,
  dice: true,
  obs: true,
  chatAutomation: true,
  externalAutomation: { streamerBot: true, mixItUp: true },
  synchronization: true
};

const chatPlatformLabels: Record<ChatPlatform, string> = {
  twitch: "Twitch",
  youtube: "YouTube"
};

const chatCommandKindLabels: Record<ChatCommandKind, string> = {
  register: "Inscription",
  join: "Join",
  leave: "Leave",
  unknown: "Ignorée"
};

const chatIntegrationStateLabels: Record<ChatIntegrationState, string> = {
  disabled: "Off",
  mock: "Mock",
  connected: "Live",
  disconnected: "Déconnecté",
  "permission-missing": "Permissions"
};

const obsCatalogStateLabels: Record<ObsCatalogHealth["state"], string> = {
  mock: "Mock",
  connected: "Live",
  stale: "À resync",
  disconnected: "Off",
  error: "Erreur"
};

const automationTriggerLabels: Record<AutomationRule["trigger"], string> = {
  manual: "Manuel",
  "participation.joined": "Join chat",
  "draw.completed": "Tirage officiel",
  "match.result.recorded": "Résultat"
};

const automationIssueCodeLabels: Record<AutomationValidationIssue["code"], string> = {
  "rule.duplicate": "Règle doublon",
  "rule.empty": "Règle incomplète",
  "obs.scene.unknown": "Scène OBS",
  "obs.source.unknown": "Source OBS",
  "media.unknown": "Média",
  "media.disabled": "Média coupé",
  "motion.reduced": "Mouvement",
  "wait.duration": "Attente",
  "variable.unknown": "Variable",
  "automation.target.unknown": "Cible",
  "automation.loop": "Boucle"
};

const automationRunStatusLabels: Record<AutomationRun["status"], string> = {
  ready: "En attente",
  completed: "Terminé",
  blocked: "Bloqué"
};

const automationRunStepStatusLabels: Record<AutomationRun["steps"][number]["status"], string> = {
  pending: "À confirmer",
  confirmed: "Confirmé",
  skipped: "Ignoré",
  automatic: "Auto"
};

const automationEffectKindLabels: Record<AutomationRunEffect["kind"], string> = {
  "obs.scene.switch": "Scène OBS",
  "obs.source.show": "Source OBS",
  "media.play": "Média",
  wait: "Attente",
  "variable.set": "Variable"
};

const automationDispatchStatusLabels: Record<AutomationDispatchPlan["status"], string> = {
  ready: "Prêt",
  blocked: "Bloqué",
  empty: "Vide"
};

const automationDispatchAdapterLabels: Record<AutomationDispatchAdapter, string> = {
  obs: "OBS",
  media: "Média",
  timer: "Timer",
  variable: "Variable"
};

const automationDispatchAvailabilityLabels: Record<AutomationDispatchAvailability, string> = {
  mock: "Mock",
  live: "Live",
  unavailable: "Off"
};

const automationDispatchBatchStatusLabels: Record<AutomationDispatchBatch["status"], string> = {
  completed: "Terminé",
  blocked: "Bloqué",
  empty: "Vide"
};

const automationDispatchReceiptStatusLabels: Record<
  AutomationDispatchBatch["receipts"][number]["status"],
  string
> = {
  mocked: "Reçu mock",
  blocked: "Bloqué"
};

const automationReadinessStatusLabels: Record<AutomationReadinessReport["status"], string> = {
  ready: "Prêt",
  attention: "À compléter",
  blocked: "Bloqué"
};

const automationReadinessCheckStatusLabels: Record<AutomationReadinessCheck["status"], string> = {
  ready: "OK",
  warning: "Alerte",
  pending: "À faire",
  blocked: "Bloqué"
};

const projectReadinessStatusLabels: Record<ProjectReadinessReport["status"], string> = {
  ready: "Prêt",
  attention: "À compléter",
  blocked: "Bloqué"
};

const projectReadinessCheckStatusLabels: Record<ProjectReadinessCheck["status"], string> = {
  ready: "OK",
  warning: "Alerte",
  pending: "À faire",
  blocked: "Bloqué"
};

function formatAutomationRunNote(run: AutomationRun): string {
  if (run.status === "completed") {
    return "Run mock terminé";
  }

  if (run.status === "blocked") {
    return `${run.blockedRuleIds.length} règle(s) bloquent le run`;
  }

  const pendingStepCount = run.steps.filter((step) => step.status === "pending").length;
  return `${pendingStepCount} confirmation(s) en attente`;
}

function formatAutomationRulesMutation(summary: UpdateAutomationRulesSummary): string {
  if (summary.status === "updated") {
    return `${summary.ruleCount} règle(s) automation sauvegardée(s)`;
  }

  return "Configuration automation inchangée";
}

function formatObsCatalogSyncTime(value: string | null): string {
  if (!value) {
    return "Seed local";
  }

  const date = new Date(value);

  if (Number.isNaN(date.getTime())) {
    return value;
  }

  return date.toLocaleTimeString("fr-FR", {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit"
  });
}

const initialProject = buildSampleProject();

export function App() {
  const [participants] = useState<Participant[]>(initialProject.participants);
  const [drawConfig, setDrawConfig] = useState<DrawConfig>(initialProject.drawConfig);
  const [drawStructureMode, setDrawStructureMode] = useState<DrawStructureMode>("single");
  const [structuredDrawPlanId, setStructuredDrawPlanId] = useState(structuredDrawPlans[0].id);
  const [isParticipationOpen, setParticipationOpen] = useState(true);
  const [setupType, setSetupType] = useState<SetupType>("leaderboard");
  const [sources, setSources] = useState<Set<SourceKey>>(
    () => new Set(["manual", "csv", "twitch", "youtube"])
  );
  const [drawAudit, setDrawAudit] = useState<DrawAudit | null>(null);
  const [drawAuditMode, setDrawAuditMode] = useState<DrawMode | null>(null);
  // UX-R6: feeds deriveControlRoomState -- ephemeral, not persisted (see
  // src/domain/controlRoomState.ts). Reset whenever participation reopens,
  // set once an official draw completes while it's closed.
  const [drawnSinceClose, setDrawnSinceClose] = useState(false);
  const [drawPersistenceNote, setDrawPersistenceNote] = useState<DrawPersistenceNote | null>(null);
  const [diceExpression, setDiceExpression] = useState(diceExpressionPresets[0]);
  const [diceAudit, setDiceAudit] = useState<DiceRollAudit | null>(null);
  const [events, setEvents] = useState<DomainEvent[]>(initialProject.events);
  const [persistenceHealth, setPersistenceHealth] = useState<PersistenceHealth>(
    checkingPersistenceHealth
  );
  const [seedSummary, setSeedSummary] = useState<SeedSummary | null>(null);
  // Shown before any project is opened -- see ProjectHub. Defaults to true
  // so a fresh launch always gates on the Hub first, regardless of
  // whether local projects already exist (per docs/ux-corrective-roadmap.md
  // UX-R2: "au lancement, afficher un Project Hub").
  const [hubVisible, setHubVisible] = useState(true);
  const [wizardOpen, setWizardOpen] = useState(false);
  // UX-R5: the operational Control Room and the configuration
  // Administration space are now two distinct workspaces instead of one
  // long scrolling page -- see docs/ux-corrective-roadmap.md UX-R5.
  // Defaults to "control" so opening a project always lands on the space
  // needed for day-to-day running, never on configuration.
  const [workspaceView, setWorkspaceView] = useState<"control" | "admin" | "tools">("control");
  // Requested after launch: sidebar links used to only scroll to a section
  // inside one long page showing every panel at once. "overview" keeps
  // that default (existing tests assert several panels visible together
  // with no navigation), but a specific panel id hides every other panel
  // so the operator can look at just Audit, or just Classement, etc.
  const [controlRoomFocus, setControlRoomFocus] = useState<ControlRoomFocus>("overview");
  const [activeProjectId, setActiveProjectId] = useState<string | null>(null);
  // Set by ProjectHub's "Rejoindre un projet" action -- there's no
  // routing, so dismissing the Hub and scrolling to the existing Sync
  // section (reusing SyncPanel as-is, see docs/ux-corrective-roadmap.md
  // UX-R2) is how joining a shared project is reached today.
  const [pendingScrollTarget, setPendingScrollTarget] = useState<string | null>(null);
  const [localProjects, setLocalProjects] = useState<ProjectSummary[]>([]);
  // The project every operational panel below reads from. Falls back to
  // the first local project when nothing has been explicitly opened from
  // the Hub yet (e.g. right after a fresh seed, before its id round-trips
  // back through activeProjectId) -- matches this app's pre-Hub behavior
  // of always operating on whichever project came back first.
  const activeProject = localProjects.find((project) => project.id === activeProjectId) ?? localProjects[0];
  // Drives UX-R4's conditional navigation -- null until the manifest for
  // the active project has actually loaded, in which case every
  // derived flag below falls back to defaultFeatureManifest (everything
  // on, matching pre-manifest behavior).
  const [featureManifest, setFeatureManifest] = useState<ProjectFeatureManifest | null>(null);
  // UX-R15: shown once after an existing (pre-Feature-Manifest) project
  // gets auto-migrated to a deduced configuration -- see the migration
  // effect below and domain/featureManifestMigration.ts.
  const [migrationNoticeVisible, setMigrationNoticeVisible] = useState(false);
  const [featureManifestMutation, setFeatureManifestMutation] = useState<string | null>(null);
  const migratedProjectIds = useRef<Set<string>>(new Set());
  // UX-R4: what's mounted below is driven by the active project's Feature
  // Manifest, not by a static hardcoded shell -- these flags are read by
  // the sidebar nav, the panels themselves, and the automation readiness
  // report, so a disabled capability disappears everywhere at once, not
  // just in one spot.
  const activeFeatureManifest = featureManifest ?? defaultFeatureManifest;
  const diceEnabled = activeFeatureManifest.dice;
  const obsEnabled = activeFeatureManifest.obs;
  const chatEnabled =
    activeFeatureManifest.registration.twitch || activeFeatureManifest.registration.youtube;
  const [localExports, setLocalExports] = useState<LocalExportSummary[]>([]);
  const [localAuditExports, setLocalAuditExports] = useState<LocalExportSummary[]>([]);
  const [localParticipants, setLocalParticipants] = useState<LocalParticipantSummary[]>([]);
  const [localQueueEntries, setLocalQueueEntries] = useState<LocalQueueEntrySummary[]>([]);
  const [localMatches, setLocalMatches] = useState<MatchSummary[]>([]);
  const [officialDrawAudits, setOfficialDrawAudits] = useState<OfficialDrawAuditSummary[]>([]);
  const [selectedOfficialDrawSnapshotId, setSelectedOfficialDrawSnapshotId] = useState<string | null>(
    null
  );
  const [openedAuditExport, setOpenedAuditExport] =
    useState<ReadOfficialDrawAuditExportSummary | null>(null);
  const [identityLinkRequests, setIdentityLinkRequests] = useState<IdentityLinkRequestSummary[]>([]);
  // UX-R10: season-scoped bans need a season list to pick from, and a
  // bulk fetch of currently-active bans so ParticipantPanel can show a
  // badge per participant without an N+1 fetch.
  const [projectSeasons, setProjectSeasons] = useState<SeasonSummary[]>([]);
  const [activeBanEvents, setActiveBanEvents] = useState<BanEventSummary[]>([]);
  const [banMutation, setBanMutation] = useState<string | null>(null);
  // UX-R11: live awareness of the local HTTP API being used by an
  // external tool (Streamer.bot, Mix It Up, a script) -- capped so it
  // stays a glance-able strip, not a growing log.
  const [localApiActivity, setLocalApiActivity] = useState<LocalApiCommandEvent[]>([]);
  // UX-R13 PANIC control: reversibly suspends the local HTTP API's mutating
  // endpoints (see local_api.rs's ensure_not_paused) so an operator can stop
  // Streamer.bot/Mix It Up/any external tool from changing anything without
  // closing the app or losing any data -- "Reprendre" just flips it back.
  const [panicActive, setPanicActive] = useState(false);
  const [panicMutation, setPanicMutation] = useState<string | null>(null);
  const [identityPlatform, setIdentityPlatform] = useState<IdentityPlatform>("twitch");
  const [identityDisplayName, setIdentityDisplayName] = useState("");
  const [identityStableId, setIdentityStableId] = useState("");
  const [normalizationSettings, setNormalizationSettings] =
    useState<GameNameNormalizationSettings>(defaultNormalizationSettings);
  const [normalizationSeparatorsText, setNormalizationSeparatorsText] = useState("");
  const [leaderboardSettings, setLeaderboardSettings] =
    useState<LeaderboardSettings>(defaultLeaderboardSettings);
  const [leaderboardMutation, setLeaderboardMutation] = useState<string | null>(null);
  // UX-R8: "admin" (tie-breaker controls visible) vs "live" (clean,
  // audience-safe display) -- see the LeaderboardPanel variant note above.
  const [leaderboardVariant, setLeaderboardVariant] = useState<"admin" | "live">("admin");
  const [manualParticipantName, setManualParticipantName] = useState("");
  const [participantCsvText, setParticipantCsvText] = useState("");
  const [participantCsvPreview, setParticipantCsvPreview] =
    useState<CsvParticipantPreviewSummary | null>(null);
  const [participantCsvImportSummary, setParticipantCsvImportSummary] =
    useState<ImportParticipantCsvSummary | null>(null);
  const [participantDraftNames, setParticipantDraftNames] = useState<Record<string, string>>({});
  const [participantMutation, setParticipantMutation] = useState<string | null>(null);
  const [matchMutation, setMatchMutation] = useState<string | null>(null);
  const [chatPlatform, setChatPlatform] = useState<ChatPlatform>("twitch");
  const [chatAuthorDisplayName, setChatAuthorDisplayName] = useState("DragonYGO");
  const [chatStablePlatformId, setChatStablePlatformId] = useState("tw_dragon");
  const [chatText, setChatText] = useState("!join");
  const [chatCommandLog, setChatCommandLog] = useState<ParsedChatCommand[]>([]);
  const [chatMutation, setChatMutation] = useState<string | null>(null);
  const [automationRules, setAutomationRules] = useState<AutomationRule[]>(sampleAutomationRules);
  const [automationRulesSummary, setAutomationRulesSummary] =
    useState<ProjectAutomationRulesSummary | null>(null);
  const [automationRulesMutation, setAutomationRulesMutation] = useState<string | null>(null);
  const [automationRulesDirty, setAutomationRulesDirty] = useState(false);
  const [automationMediaEnabled, setAutomationMediaEnabled] = useState(true);
  const [automationReducedMotion, setAutomationReducedMotion] = useState(false);
  const [selectedAutomationTrigger, setSelectedAutomationTrigger] =
    useState<AutomationTrigger>("participation.joined");
  const [obsCatalogConnection, setObsCatalogConnection] = useState<ObsCatalogConnection>({
    mode: "mock",
    connected: false,
    lastError: null
  });
  const [obsCatalogSnapshot, setObsCatalogSnapshot] = useState<ObsCatalogSnapshot | null>(null);
  const [obsCatalogNote, setObsCatalogNote] = useState<string | null>(null);
  const [automationRun, setAutomationRun] = useState<AutomationRun | null>(null);
  const [automationDispatchBatch, setAutomationDispatchBatch] =
    useState<AutomationDispatchBatch | null>(null);
  const [automationRunNote, setAutomationRunNote] = useState<string | null>(null);
  const [exportSummary, setExportSummary] = useState<ExportSummary | null>(null);
  const [drawAuditExportSummary, setDrawAuditExportSummary] =
    useState<ExportOfficialDrawAuditSummary | null>(null);
  const [importSummary, setImportSummary] = useState<ImportSummary | null>(null);

  const preview = useMemo(
    () => previewDraw(participants, drawConfig, initialProject.history),
    [drawConfig, participants]
  );
  const leaderboardParticipants = useMemo<Participant[]>(() => {
    if (localParticipants.length === 0) {
      return participants;
    }

    return localParticipants.map((participant) => ({
      id: participant.id,
      displayName: participant.displayName,
      normalizedGameName: participant.normalizedGameName,
      status: participant.status,
      identities: [],
      createdAt: participant.createdAt,
      updatedAt: participant.updatedAt
    }));
  }, [localParticipants, participants]);
  const leaderboardMatches = useMemo<MatchResult[]>(() => {
    if (localMatches.length === 0) {
      return initialProject.matches;
    }

    return localMatches
      .filter((match) => match.status === "completed")
      .map((match) => ({
        id: match.id,
        participantAId: match.participantAId,
        participantBId: match.participantBId,
        winnerId: match.winnerId,
        isForfeit: match.resultType === "forfeit"
      }));
  }, [localMatches]);
  const leaderboardPenaltyPoints = useMemo(() => {
    const map: Record<string, number> = {};
    for (const participant of localParticipants) {
      if (participant.penaltyPoints < 0) {
        map[participant.id] = participant.penaltyPoints;
      }
    }
    return map;
  }, [localParticipants]);
  const leaderboard = useMemo(
    () =>
      computeLeaderboard(
        leaderboardParticipants,
        leaderboardMatches,
        {
          ...defaultLeaderboardRules,
          tieBreakers: leaderboardSettings.tieBreakers
        },
        leaderboardPenaltyPoints
      ),
    [leaderboardMatches, leaderboardParticipants, leaderboardSettings, leaderboardPenaltyPoints]
  );
  const structuredDrawPlan =
    structuredDrawPlans.find((plan) => plan.id === structuredDrawPlanId) ?? structuredDrawPlans[0];
  const participantNamesById = useMemo(() => {
    const names = new Map<string, string>();

    for (const participant of participants) {
      names.set(participant.id, participant.displayName);
    }

    for (const participant of localParticipants) {
      names.set(participant.id, participant.displayName);
    }

    return names;
  }, [localParticipants, participants]);
  const officialDrawHistory = useMemo<OfficialDrawReplayItem[]>(
    () =>
      officialDrawAudits.map((audit) => {
        const replay = summarizeDrawAuditReplay(audit.audit, participantNamesById);

        return {
          ...audit,
          source: "sqlite",
          replay,
          selectedNames:
            replay?.selectedNames ??
            audit.selectedParticipantIds.map(
              (participantId) => participantNamesById.get(participantId) ?? participantId
            )
        };
      }),
    [officialDrawAudits, participantNamesById]
  );
  const openedAuditExportReplay = useMemo<OfficialDrawReplayItem | null>(() => {
    if (!openedAuditExport) {
      return null;
    }

    const replay = summarizeDrawAuditReplay(openedAuditExport.audit, participantNamesById);

    return {
      projectId: openedAuditExport.projectId,
      seasonId: openedAuditExport.seasonId,
      snapshotId: openedAuditExport.snapshotId,
      eventId: openedAuditExport.eventId,
      createdAt: openedAuditExport.createdAt,
      actorId: openedAuditExport.actorId,
      installationId: openedAuditExport.installationId,
      seed: openedAuditExport.seed,
      selectedCount: openedAuditExport.selectedCount,
      selectedParticipantIds: openedAuditExport.selectedParticipantIds,
      audit: openedAuditExport.audit,
      source: "file",
      replay,
      selectedNames:
        replay?.selectedNames ??
        openedAuditExport.selectedParticipantIds.map(
          (participantId) => participantNamesById.get(participantId) ?? participantId
        ),
      fileName: openedAuditExport.fileName,
      path: openedAuditExport.path,
      exportedAt: openedAuditExport.exportedAt
    };
  }, [openedAuditExport, participantNamesById]);
  const selectedOfficialDraw = useMemo(() => {
    if (officialDrawHistory.length === 0) {
      return null;
    }

    return (
      officialDrawHistory.find((item) => item.snapshotId === selectedOfficialDrawSnapshotId) ??
      officialDrawHistory[0]
    );
  }, [officialDrawHistory, selectedOfficialDrawSnapshotId]);
  const selectedReplayItem = openedAuditExportReplay ?? selectedOfficialDraw;
  const chatIntegrations = useMemo(
    () =>
      evaluateChatIntegrations([
        {
          platform: "twitch",
          enabled: sources.has("twitch"),
          mode: "mock",
          connected: false,
          grantedPermissions: [],
          requiredPermissions: defaultChatIntegrationPermissions.twitch
        },
        {
          platform: "youtube",
          enabled: sources.has("youtube"),
          mode: "mock",
          connected: false,
          grantedPermissions: [],
          requiredPermissions: defaultChatIntegrationPermissions.youtube
        }
      ]),
    [sources]
  );
  const obsCatalogHealth = useMemo(
    () => summarizeObsCatalogHealth(obsCatalogConnection, obsCatalogSnapshot),
    [obsCatalogConnection, obsCatalogSnapshot]
  );
  const automationCatalog = useMemo<AutomationCatalog>(
    () =>
      mergeObsCatalogIntoAutomationCatalog(
        {
          ...sampleAutomationCatalog,
          mediaEnabled: automationMediaEnabled,
          reducedMotion: automationReducedMotion
        },
        obsCatalogSnapshot
      ),
    [automationMediaEnabled, automationReducedMotion, obsCatalogSnapshot]
  );
  const automationValidation = useMemo(
    () => validateAutomationRules(automationRules, automationCatalog),
    [automationCatalog, automationRules]
  );
  const automationExecutionPlan = useMemo(
    () =>
      prepareAutomationExecutionPlan(
        automationRules,
        automationCatalog,
        selectedAutomationTrigger
      ),
    [automationCatalog, automationRules, selectedAutomationTrigger]
  );
  const automationRunEffects = useMemo(
    () => (automationRun ? buildAutomationRunEffects(automationRun) : []),
    [automationRun]
  );
  const automationDispatchCapabilities = useMemo(
    () => ({
      obs:
        obsCatalogHealth.state === "mock"
          ? ("mock" as const)
          : obsCatalogHealth.state === "connected"
            ? ("live" as const)
            : ("unavailable" as const),
      media: automationMediaEnabled ? ("mock" as const) : ("unavailable" as const),
      timer: "mock" as const,
      variable: "mock" as const
    }),
    [automationMediaEnabled, obsCatalogHealth.state]
  );
  const automationDispatchPlan = useMemo(
    () => prepareAutomationDispatchPlan(automationRunEffects, automationDispatchCapabilities),
    [automationDispatchCapabilities, automationRunEffects]
  );
  const automationReadinessReport = useMemo(
    () =>
      buildAutomationReadinessReport({
        validation: automationValidation,
        obsCatalogHealth,
        executionPlan: automationExecutionPlan,
        run: automationRun,
        effectCount: automationRunEffects.length,
        dispatchPlan: automationDispatchPlan,
        dispatchBatch: automationDispatchBatch,
        obsEnabled
      }),
    [
      automationDispatchBatch,
      automationDispatchPlan,
      automationExecutionPlan,
      automationRun,
      automationRunEffects.length,
      automationValidation,
      obsCatalogHealth,
      obsEnabled
    ]
  );
  const projectReadinessReport = useMemo(
    () =>
      buildProjectReadinessReport({
        persistence: persistenceHealth,
        chatIntegrations,
        drawPreview: preview,
        selectedDrawCount: drawConfig.selectedCount,
        leaderboardRows: leaderboard,
        completedMatchCount: leaderboardMatches.length,
        automation: automationReadinessReport
      }),
    [
      automationReadinessReport,
      chatIntegrations,
      drawConfig.selectedCount,
      leaderboard,
      leaderboardMatches.length,
      persistenceHealth,
      preview
    ]
  );

  const pendingMatchCount = useMemo(
    () => localMatches.filter((match) => match.status === "pending").length,
    [localMatches]
  );
  const controlRoomStateDerivation = useMemo(
    () =>
      deriveControlRoomState({
        participationOpen: isParticipationOpen,
        eligibleCount: preview.eligibleCount,
        selectedCount: drawConfig.selectedCount,
        drawnSinceClose,
        pendingMatchCount
      }),
    [drawConfig.selectedCount, drawnSinceClose, isParticipationOpen, pendingMatchCount, preview.eligibleCount]
  );

  useEffect(() => {
    setAutomationRun(null);
    setAutomationRunNote(null);
  }, [automationExecutionPlan]);

  useEffect(() => {
    setAutomationDispatchBatch(null);
  }, [automationDispatchPlan]);

  useEffect(() => {
    if (isParticipationOpen) {
      setDrawnSinceClose(false);
    }
  }, [isParticipationOpen]);

  useEffect(() => {
    if (drawAuditMode === "official" && drawAudit) {
      setDrawnSinceClose(true);
    }
  }, [drawAudit, drawAuditMode]);

  useEffect(() => {
    void refreshPersistenceHealth();
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    void listenForLocalApiCommands((event) => {
      setLocalApiActivity((current) => [event, ...current].slice(0, 5));
      // Whichever project the command targeted, a full refresh keeps the
      // Control Room in sync with whatever the external tool just did --
      // refreshPersistenceHealth() already falls back sensibly when no
      // specific project id is given.
      void refreshPersistenceHealth();
    }).then((fn) => {
      unlisten = fn;
    });

    return () => unlisten?.();
  }, []);

  useEffect(() => {
    void getPanicMode().then((active) => {
      if (active !== null) {
        setPanicActive(active);
      }
    });
  }, []);

  // UX-R15: an existing project created before the Feature Manifest
  // existed has configuredAt: null -- previously that silently fell back
  // to defaultFeatureManifest (everything on) with no persisted record and
  // no way to review it. This deduces and *saves* a real starting
  // configuration the first time such a project is opened (see
  // domain/featureManifestMigration.ts for what it can and can't
  // honestly infer), then shows a one-time notice pointing at
  // Administration to review it. Guarded by migratedProjectIds so it only
  // ever runs once per project per session -- after the first save,
  // configuredAt is no longer null, so the condition below naturally
  // stops matching on the next refresh anyway.
  useEffect(() => {
    if (!activeProject || !featureManifest || featureManifest.configuredAt !== null) {
      return;
    }

    if (migratedProjectIds.current.has(activeProject.id)) {
      return;
    }
    migratedProjectIds.current.add(activeProject.id);

    void (async () => {
      const acquisitionMode = await getInstallationAcquisitionMode();
      const deduced = deduceInitialFeatureManifest({
        automationRules: automationRulesSummary?.rules ?? [],
        acquisitionMode
      });
      const result = await updateProjectFeatureManifest(activeProject.id, {
        ...deduced,
        configuredAt: null
      });

      if (result?.manifest) {
        setFeatureManifest(result.manifest);
        setMigrationNoticeVisible(true);
      }
    })();
  }, [activeProject, featureManifest, automationRulesSummary]);

  useEffect(() => {
    if (!pendingScrollTarget || hubVisible) {
      return;
    }

    const element = document.getElementById(pendingScrollTarget);
    // jsdom (used by the Vitest suite) doesn't implement scrollIntoView --
    // caught by a real test run, not assumed. Guarding it is also just
    // more correct regardless of environment: don't let a missing DOM API
    // throw out of a passive effect.
    if (typeof element?.scrollIntoView === "function") {
      element.scrollIntoView({ behavior: "smooth", block: "start" });
    }
    setPendingScrollTarget(null);
  }, [pendingScrollTarget, hubVisible]);

  // `preferredProjectId` lets a caller that just opened, created, or
  // imported a specific project (see ProjectHub) load data for *that*
  // project rather than whichever one happens to sort first -- falling
  // back to the first project preserves the exact behavior every
  // existing call site (including the mount effect below) already relied
  // on before project selection existed.
  async function refreshPersistenceHealth(preferredProjectId?: string | null) {
    const [health, projects, exports, auditExports] = await Promise.all([
      readDatabaseHealth(),
      listLocalProjects(),
      listLocalExports(),
      listLocalOfficialDrawAuditExports()
    ]);
    const targetProject =
      projects.find((project) => project.id === preferredProjectId) ?? projects[0];
    let projectParticipants: LocalParticipantSummary[] = [];
    let projectQueueEntries: LocalQueueEntrySummary[] = [];
    let projectMatches: MatchSummary[] = [];
    let projectIdentityRequests: IdentityLinkRequestSummary[] = [];
    let projectOfficialDrawAudits: OfficialDrawAuditSummary[] = [];
    let projectNormalizationSettings: GameNameNormalizationSettings | null = defaultNormalizationSettings;
    let projectLeaderboardSettings: LeaderboardSettings | null = defaultLeaderboardSettings;
    let projectAutomationRulesSummary: ProjectAutomationRulesSummary | null = null;
    let projectFeatureManifest: ProjectFeatureManifest | null = null;
    let seasons: SeasonSummary[] = [];
    let banEvents: BanEventSummary[] = [];

    if (targetProject) {
      [
        projectParticipants,
        projectQueueEntries,
        projectMatches,
        projectIdentityRequests,
        projectNormalizationSettings,
        projectLeaderboardSettings,
        projectOfficialDrawAudits,
        projectAutomationRulesSummary,
        projectFeatureManifest,
        seasons,
        banEvents
      ] = await Promise.all([
        listProjectParticipants(targetProject.id),
        listProjectQueueEntries(targetProject.id),
        listProjectMatches(targetProject.id),
        listIdentityLinkRequests(targetProject.id),
        getProjectNormalizationSettings(targetProject.id),
        getProjectLeaderboardSettings(targetProject.id),
        listOfficialDrawAudits(targetProject.id, 8),
        getProjectAutomationRules(targetProject.id),
        getProjectFeatureManifest(targetProject.id),
        listProjectSeasons(targetProject.id),
        listActiveProjectBanEvents(targetProject.id)
      ]);
      setActiveProjectId(targetProject.id);
    }
    setFeatureManifest(projectFeatureManifest);
    setProjectSeasons(seasons);
    setActiveBanEvents(banEvents);

    setPersistenceHealth(health);
    setLocalProjects(projects);
    setLocalExports(exports);
    setLocalAuditExports(auditExports);
    setLocalParticipants(projectParticipants);
    setLocalQueueEntries(projectQueueEntries);
    setLocalMatches(projectMatches);
    setIdentityLinkRequests(projectIdentityRequests);
    setOfficialDrawAudits(projectOfficialDrawAudits);
    setAutomationRulesSummary(projectAutomationRulesSummary);
    setAutomationRules(projectAutomationRulesSummary?.rules ?? sampleAutomationRules);
    setAutomationRulesDirty(false);
    if (projectNormalizationSettings) {
      setNormalizationSettings(projectNormalizationSettings);
      setNormalizationSeparatorsText(projectNormalizationSettings.ignoredSeparators.join(", "));
    }
    if (projectLeaderboardSettings) {
      setLeaderboardSettings({
        tieBreakers: normalizeTieBreakers(projectLeaderboardSettings.tieBreakers)
      });
    }
    setParticipantDraftNames((current) => {
      const next = { ...current };
      for (const participant of projectParticipants) {
        next[participant.id] = next[participant.id] ?? participant.displayName;
      }
      return next;
    });
  }

  // UX-R15: the review/adjust half of the migration story -- lets an
  // operator correct whatever domain/featureManifestMigration.ts deduced
  // (or fine-tune a manifest the creation wizard set), reusing the exact
  // same updateProjectFeatureManifest the wizard itself calls.
  async function handleUpdateFeatureManifest(manifest: ProjectFeatureManifest) {
    const project = activeProject;

    if (!project) {
      return;
    }

    const result = await updateProjectFeatureManifest(project.id, manifest);

    if (result?.manifest) {
      setFeatureManifest(result.manifest);
      setFeatureManifestMutation(
        result.status === "updated" ? "Configuration enregistrée" : "Déjà à jour"
      );
    } else {
      setFeatureManifestMutation("Indisponible en prévisualisation web");
    }
  }

  async function handleSeedLocalProject() {
    const summary = await seedLocalSampleProject();
    setSeedSummary(summary);
    await refreshPersistenceHealth(summary?.projectId);
  }

  async function handleExportLocalProject(projectId: string) {
    setExportSummary(await exportLocalProject(projectId));
    await refreshPersistenceHealth(activeProjectId);
  }

  async function handleImportLocalExport(fileName: string) {
    const summary = await importLocalExport(fileName);
    setImportSummary(summary);
    await refreshPersistenceHealth(summary?.projectId);
  }

  async function handleSaveAutomationRules() {
    const project = activeProject;

    if (!project) {
      setAutomationRulesMutation("Aucun projet SQLite actif");
      return;
    }

    try {
      const result = await updateProjectAutomationRules(project.id, automationRules);

      if (result) {
        setAutomationRulesMutation(formatAutomationRulesMutation(result));
        setAutomationRulesDirty(false);
      }

      await refreshPersistenceHealth();
    } catch (error) {
      const rawMessage = error instanceof Error ? error.message : "erreur inconnue";
      setAutomationRulesMutation(
        `Sauvegarde automation impossible : ${humanizeStorageError(rawMessage).summary}`
      );
    }
  }

  async function handleResetAutomationRules() {
    const project = activeProject;

    setAutomationRules(sampleAutomationRules);
    setAutomationRulesSummary(null);
    setAutomationRulesDirty(true);

    if (!project) {
      setAutomationRulesMutation("Seed automation restauré en mémoire");
      return;
    }

    try {
      const result = await updateProjectAutomationRules(project.id, sampleAutomationRules);

      if (result) {
        setAutomationRulesMutation(formatAutomationRulesMutation(result));
        setAutomationRulesDirty(false);
      }

      await refreshPersistenceHealth();
    } catch (error) {
      const rawMessage = error instanceof Error ? error.message : "erreur inconnue";
      setAutomationRulesMutation(
        `Reset automation impossible : ${humanizeStorageError(rawMessage).summary}`
      );
    }
  }

  function handleAutomationRuleEnabledChange(ruleId: string, enabled: boolean) {
    setAutomationRules((current) =>
      current.map((rule) => (rule.id === ruleId ? { ...rule, enabled } : rule))
    );
    setAutomationRulesDirty(true);
    setAutomationRulesMutation("Modifications automation non sauvegardées");
  }

  function handleAutomationRuleTriggerChange(ruleId: string, trigger: AutomationTrigger) {
    setAutomationRules((current) =>
      current.map((rule) => (rule.id === ruleId ? { ...rule, trigger } : rule))
    );
    setAutomationRulesDirty(true);
    setAutomationRulesMutation("Modifications automation non sauvegardées");
  }

  async function handleCreateManualParticipant() {
    const project = activeProject;

    if (!project || manualParticipantName.trim().length === 0) {
      return;
    }

    const result = await createManualParticipant(project.id, manualParticipantName);

    if (result?.status === "created") {
      setManualParticipantName("");
      setParticipantMutation(`${result.participant.displayName} ajouté`);
    } else if (result?.status === "duplicate") {
      setParticipantMutation(`${result.participant.displayName} existe déjà`);
    }

    await refreshPersistenceHealth();
  }

  async function handlePreviewParticipantCsv() {
    const project = activeProject;

    if (!project || participantCsvText.trim().length === 0) {
      return;
    }

    const result = await previewParticipantCsv(project.id, participantCsvText);
    setParticipantCsvPreview(result);
    setParticipantCsvImportSummary(null);

    if (result) {
      setParticipantMutation(
        `${result.creatableCount} à importer, ${result.duplicateCount} doublon, ${result.invalidCount} invalide`
      );
    }
  }

  async function handleImportParticipantCsv() {
    const project = activeProject;

    if (!project || participantCsvText.trim().length === 0) {
      return;
    }

    const result = await importParticipantCsv(project.id, participantCsvText);
    setParticipantCsvImportSummary(result);
    setParticipantCsvPreview(result?.preview ?? null);

    if (result?.status === "imported") {
      setParticipantMutation(`${result.createdCount} participant(s) importé(s)`);
    } else if (result?.status === "noChanges") {
      setParticipantMutation("Aucune ligne CSV importable");
    }

    await refreshPersistenceHealth();
  }

  async function handleRollbackParticipantCsvImport() {
    const project = activeProject;
    const importBatchId = participantCsvImportSummary?.importBatchId;

    if (!project || !importBatchId) {
      return;
    }

    const result = await rollbackParticipantCsvImport(project.id, importBatchId);

    if (result?.status === "rolledBack") {
      setParticipantMutation(`${result.removedCount} participant(s) retiré(s)`);
      setParticipantCsvImportSummary(null);
      setParticipantCsvPreview(null);
    } else if (result?.status === "blocked") {
      const names = result.blockedParticipants
        .map((participant) => participant.displayName)
        .slice(0, 3)
        .join(", ");
      setParticipantMutation(`Rollback bloqué : ${names}`);
    } else if (result?.status === "alreadyRolledBack") {
      setParticipantMutation("Import CSV déjà annulé");
      setParticipantCsvImportSummary(null);
      setParticipantCsvPreview(null);
    }

    await refreshPersistenceHealth();
  }

  async function handleRequestIdentityLink() {
    const project = activeProject;

    if (!project || !identityDisplayName.trim() || !identityStableId.trim()) {
      return;
    }

    const result = await requestIdentityLink(
      project.id,
      identityPlatform,
      identityStableId,
      identityDisplayName
    );

    if (result?.status === "pendingReview" && result.request) {
      setParticipantMutation(
        `${result.request.displayName} attend validation pour ${result.request.participantDisplayName}`
      );
    } else if (result?.status === "pendingExisting" && result.request) {
      setParticipantMutation(`${result.request.displayName} est déjà en attente`);
    } else if (result?.status === "createdAndLinked" && result.participant) {
      setParticipantMutation(`${result.participant.displayName} créé et lié`);
      setIdentityDisplayName("");
      setIdentityStableId("");
    } else if (result?.status === "alreadyLinked" && result.participant) {
      setParticipantMutation(`${result.participant.displayName} possède déjà cette identité`);
    }

    await refreshPersistenceHealth();
  }

  async function handleResolveIdentityLinkRequest(
    requestId: string,
    decision: "approve" | "reject"
  ) {
    const project = activeProject;

    if (!project) {
      return;
    }

    const result = await resolveIdentityLinkRequest(project.id, requestId, decision);

    if (result?.status === "approved") {
      setParticipantMutation(`${result.request.displayName} lié à ${result.participant.displayName}`);
    } else if (result?.status === "rejected") {
      setParticipantMutation(`${result.request.displayName} rejeté`);
    }

    await refreshPersistenceHealth();
  }

  async function handleUpdateNormalizationSettings() {
    const project = activeProject;

    if (!project) {
      return;
    }

    const result = await updateProjectNormalizationSettings(project.id, {
      ...normalizationSettings,
      ignoredSeparators: normalizationSeparatorsText
        .split(",")
        .map((separator) => separator.trim())
        .filter(Boolean)
    });

    if (result?.status === "updated") {
      setParticipantMutation("Normalisation mise à jour");
    } else if (result?.status === "unchanged") {
      setParticipantMutation("Normalisation déjà à jour");
    } else if (result?.status === "conflict") {
      const names = result.conflicts
        .flatMap((conflict) => conflict.participants.map((participant) => participant.displayName))
        .slice(0, 4)
        .join(", ");
      setParticipantMutation(`Conflit de normalisation : ${names}`);
    }

    await refreshPersistenceHealth();
  }

  async function handleUpdateLeaderboardTieBreaker(
    index: number,
    tieBreaker: LeaderboardTieBreaker
  ) {
    const project = activeProject;
    const currentTieBreakers = normalizeTieBreakers(leaderboardSettings.tieBreakers);
    const nextTieBreakers = currentTieBreakers.map((current, currentIndex) =>
      currentIndex === index ? tieBreaker : current
    );
    const normalizedTieBreakers = normalizeTieBreakers(nextTieBreakers);
    const nextSettings: LeaderboardSettings = {
      tieBreakers: normalizedTieBreakers
    };

    setLeaderboardSettings(nextSettings);

    if (!project) {
      setLeaderboardMutation("Tri local mis à jour");
      return;
    }

    const result = await updateProjectLeaderboardSettings(project.id, nextSettings);

    if (result?.settings) {
      setLeaderboardSettings({
        tieBreakers: normalizeTieBreakers(result.settings.tieBreakers)
      });
    }

    if (result?.status === "updated") {
      setLeaderboardMutation("Tri enregistré");
    } else if (result?.status === "unchanged") {
      setLeaderboardMutation("Tri déjà à jour");
    }

    await refreshPersistenceHealth();
  }

  async function handleUpdateParticipantStatus(
    participantId: string,
    status: LocalParticipantSummary["status"]
  ) {
    const project = activeProject;

    if (!project) {
      return;
    }

    const result = await updateParticipantStatus(project.id, participantId, status);

    if (result?.status === "updated") {
      setParticipantMutation(
        `${result.participant.displayName} : ${participantStatusLabels[result.participant.status]}`
      );
    }

    await refreshPersistenceHealth();
  }

  async function handleBanParticipant(
    participantId: string,
    scope: BanScope,
    seasonId: string | null
  ) {
    const project = activeProject;

    if (!project) {
      return;
    }

    try {
      const result = await banParticipant(project.id, participantId, scope, seasonId, null);

      if (result) {
        const scopeLabel = scope === "project" ? "projet entier" : "cette saison";
        setBanMutation(`${result.participant.displayName} banni pour ${scopeLabel}`);
      }
    } catch (error) {
      const rawMessage = error instanceof Error ? error.message : "erreur inconnue";
      setBanMutation(`Bannissement impossible : ${humanizeStorageError(rawMessage).summary}`);
    }

    await refreshPersistenceHealth();
  }

  async function handleLiftParticipantBan(banEventId: string) {
    const project = activeProject;

    if (!project) {
      return;
    }

    try {
      const result = await liftParticipantBan(project.id, banEventId);

      if (result) {
        setBanMutation(`${result.participant.displayName} : bannissement levé`);
      }
    } catch (error) {
      const rawMessage = error instanceof Error ? error.message : "erreur inconnue";
      setBanMutation(`Levée du bannissement impossible : ${humanizeStorageError(rawMessage).summary}`);
    }

    await refreshPersistenceHealth();
  }

  // One-click "Join" -- the organizer's manual equivalent of the
  // participant typing !join in chat, for participants with no linked
  // chat identity (manual/CSV entries).
  async function handleJoinParticipant(participantId: string) {
    const project = activeProject;

    if (!project) {
      return;
    }

    try {
      const result = await joinParticipantToQueue(project.id, participantId);

      if (result?.status === "joined") {
        setParticipantMutation(`${result.participant.displayName} : ajouté à la file`);
      } else if (result?.status === "alreadyQueued") {
        setParticipantMutation(`${result.participant.displayName} : déjà en file`);
      } else if (result?.status === "participantBlocked") {
        setParticipantMutation(`${result.participant.displayName} : statut incompatible avec la file`);
      }
    } catch (error) {
      const rawMessage = error instanceof Error ? error.message : "erreur inconnue";
      setParticipantMutation(`Ajout à la file impossible : ${humanizeStorageError(rawMessage).summary}`);
    }

    await refreshPersistenceHealth();
  }

  // "Suspendu pendant 1 tour" (optionally with a point penalty) -- see
  // storage::suspend_participant's doc comment for why this has no
  // stored duration: it's lifted the moment the duel workflow performs
  // its next player draw (handleLiftAllActiveSuspensions).
  async function handleSuspendParticipant(participantId: string, penaltyPoints: number) {
    const project = activeProject;

    if (!project) {
      return;
    }

    try {
      const result = await suspendParticipant(project.id, participantId, penaltyPoints);

      if (result) {
        const penaltyNote = penaltyPoints < 0 ? ` (pénalité ${penaltyPoints} pt)` : "";
        setParticipantMutation(`${result.participant.displayName} : suspendu pour ce tour${penaltyNote}`);
      }
    } catch (error) {
      const rawMessage = error instanceof Error ? error.message : "erreur inconnue";
      setParticipantMutation(`Suspension impossible : ${humanizeStorageError(rawMessage).summary}`);
    }

    await refreshPersistenceHealth();
  }

  async function handleRenameParticipant(participantId: string) {
    const project = activeProject;
    const draftName = participantDraftNames[participantId]?.trim();

    if (!project || !draftName) {
      return;
    }

    const result = await renameParticipant(project.id, participantId, draftName);

    if (result?.status === "updated") {
      setParticipantMutation(
        `${result.previousDisplayName ?? "Participant"} → ${result.participant.displayName}`
      );
      setParticipantDraftNames((current) => ({
        ...current,
        [participantId]: result.participant.displayName
      }));
    } else if (result?.status === "duplicate") {
      setParticipantMutation(`${result.participant.displayName} utilise déjà ce pseudo`);
    }

    await refreshPersistenceHealth();
  }

  async function handleDeleteOrArchiveParticipant(participantId: string) {
    const project = activeProject;

    if (!project) {
      return;
    }

    const result = await deleteOrArchiveParticipant(project.id, participantId);

    if (result?.status === "deleted") {
      setParticipantMutation("Participant retire");
    } else if (result?.status === "archived" && result.participant) {
      setParticipantMutation(`${result.participant.displayName} archive`);
    } else if (result?.status === "alreadyArchived" && result.participant) {
      setParticipantMutation(`${result.participant.displayName} deja archive`);
    }

    await refreshPersistenceHealth();
  }

  async function handleRecordMatchResult(
    matchId: string,
    resultType: MatchResultType,
    winnerId: string | null = null,
    forfeitParticipantId: string | null = null
  ) {
    const project = activeProject;

    if (!project) {
      return;
    }

    const result = await recordMatchResult(project.id, matchId, {
      resultType,
      winnerId,
      forfeitParticipantId
    });

    if (result?.status === "recorded") {
      setMatchMutation(matchResultMutationMessage(result.matchSummary));

      if (result.eventId) {
        const eventId = result.eventId;
        setEvents((current) => [
          {
            id: eventId,
            type: "match.result.recorded",
            projectId: project.id,
            seasonId: result.matchSummary.seasonId ?? undefined,
            actorId: "user_creator",
            installationId: "install_local",
            occurredAt: new Date().toISOString(),
            payload: {
              matchId: result.matchSummary.id,
              resultType: result.matchSummary.resultType,
              winnerId: result.matchSummary.winnerId,
              previousWinnerId: result.previousWinnerId,
              forfeitParticipantId: result.matchSummary.forfeitParticipantId,
              previousForfeitParticipantId: result.previousForfeitParticipantId,
              undoOfEventId: result.undoOfEventId
            }
          },
          ...current
        ]);
      }
    } else if (result?.status === "unchanged") {
      setMatchMutation("Résultat déjà à jour");
    }

    await refreshPersistenceHealth();
  }

  async function handleUndoMatchResult(matchId: string) {
    const project = activeProject;

    if (!project) {
      return;
    }

    let result: Awaited<ReturnType<typeof undoMatchResult>>;

    try {
      result = await undoMatchResult(project.id, matchId);
    } catch {
      setMatchMutation("Aucune correction à annuler");
      return;
    }

    if (result?.status === "undone") {
      setMatchMutation(`Correction annulée - ${matchStatusLabel(result.matchSummary)}`);

      if (result.eventId) {
        const eventId = result.eventId;
        setEvents((current) => [
          {
            id: eventId,
            type: "match.result.recorded",
            projectId: project.id,
            seasonId: result.matchSummary.seasonId ?? undefined,
            actorId: "user_creator",
            installationId: "install_local",
            occurredAt: new Date().toISOString(),
            payload: {
              matchId: result.matchSummary.id,
              resultType: result.matchSummary.resultType,
              winnerId: result.matchSummary.winnerId,
              previousWinnerId: result.previousWinnerId,
              forfeitParticipantId: result.matchSummary.forfeitParticipantId,
              previousForfeitParticipantId: result.previousForfeitParticipantId,
              undoOfEventId: result.undoOfEventId
            }
          },
          ...current
        ]);
      }
    } else if (result?.status === "unchanged") {
      setMatchMutation("Aucune correction à annuler");
    }

    await refreshPersistenceHealth();
  }

  // UX-R13: swaps a no-show out of a still-pending match for a substitute
  // without touching the other participant or re-running the draw --
  // storage::replace_match_participant enforces the invariants (pending
  // match only, active replacement not already on either side).
  async function handleReplaceMatchParticipant(
    matchId: string,
    absentParticipantId: string,
    replacementParticipantId: string
  ) {
    const project = activeProject;

    if (!project) {
      return;
    }

    try {
      const result: ReplaceMatchParticipantSummary | null = await replaceMatchParticipant(
        project.id,
        matchId,
        absentParticipantId,
        replacementParticipantId
      );

      if (result) {
        setMatchMutation(
          `Remplacement effectué - ${result.matchSummary.participantADisplayName} vs ${result.matchSummary.participantBDisplayName}`
        );
      } else {
        setMatchMutation("Remplacement indisponible en prévisualisation web");
      }
    } catch (error) {
      const rawMessage = error instanceof Error ? error.message : "erreur inconnue";
      const { summary } = humanizeStorageError(rawMessage);
      setMatchMutation(`Remplacement impossible : ${summary}`);
    }

    await refreshPersistenceHealth();
  }

  // UX-R13 PANIC control: purely in-memory on the Rust side (see
  // local_api.rs's paused AtomicBool), so activating/deactivating never
  // touches the database -- there is nothing to lose or roll back.
  async function handleActivatePanicMode() {
    const applied = await activatePanicMode();

    if (applied) {
      setPanicActive(true);
      setPanicMutation("Automatisations externes suspendues");
    } else {
      setPanicMutation("Indisponible en prévisualisation web");
    }
  }

  async function handleDeactivatePanicMode() {
    const applied = await deactivatePanicMode();

    if (applied) {
      setPanicActive(false);
      setPanicMutation("Automatisations externes reprises");
    } else {
      setPanicMutation("Indisponible en prévisualisation web");
    }
  }

  function handleUseMockChatScenario(index: number) {
    const scenario = mockChatScenarios[index];

    if (!scenario) {
      return;
    }

    setChatPlatform(scenario.platform);
    setChatAuthorDisplayName(scenario.authorDisplayName);
    setChatStablePlatformId(scenario.authorStableId);
    setChatText(scenario.text);
  }

  async function handleParseChatMessage() {
    if (chatText.trim().length === 0) {
      setChatMutation("Message chat vide");
      return;
    }

    const message = buildMockChatMessage({
      platform: chatPlatform,
      authorDisplayName: chatAuthorDisplayName,
      authorStableId: chatStablePlatformId,
      text: chatText
    });
    const parsedCommand = parseChatCommand(message);

    setChatCommandLog((current) => [parsedCommand, ...current].slice(0, 8));
    setChatMutation(chatCommandMutationMessage(parsedCommand));

    if (!isActionableChatCommand(parsedCommand)) {
      return;
    }

    const project = activeProject;
    if (project) {
      try {
        const applied = await applyChatCommand(project.id, {
          platform: parsedCommand.platform,
          stablePlatformId: parsedCommand.stablePlatformId,
          displayName: parsedCommand.displayName,
          commandKind: parsedCommand.kind,
          gameName: parsedCommand.gameName,
          rawText: parsedCommand.rawText,
          messageId: parsedCommand.messageId,
          receivedAt: parsedCommand.receivedAt
        });

        if (applied) {
          setChatMutation(chatCommandApplyMutationMessage(applied));
          await refreshPersistenceHealth();
        }
      } catch (error) {
        const rawMessage = error instanceof Error ? error.message : "erreur inconnue";
        setChatMutation(
          `Commande chat non appliquée : ${humanizeStorageError(rawMessage).summary}`
        );
        return;
      }
    }

    const eventType = chatEventTypeForCommand(parsedCommand.kind);

    if (!eventType) {
      return;
    }

    setEvents((current) => [
      {
        id: `event_${message.id}`,
        type: eventType,
        projectId: activeProject?.id ?? "project_poolaupot",
        seasonId: "season_ygo_2026",
        actorId: "chat_mock",
        installationId: "install_local",
        occurredAt: parsedCommand.receivedAt,
        payload: {
          source: "mock-chat",
          command: parsedCommand
        }
      },
      ...current
    ]);
  }

  function toggleSource(source: SourceKey) {
    setSources((current) => {
      const next = new Set(current);
      if (next.has(source)) {
        next.delete(source);
      } else {
        next.add(source);
      }
      return next;
    });
  }

  async function runDraw(mode: DrawMode) {
    const seed = createEntropySeed(`poolaupot-${mode}-${drawStructureMode}`);
    const run =
      drawStructureMode === "structured"
        ? runStructuredWeightedDraw(preview, structuredDrawPlan, createSeededRandom(seed))
        : runWeightedDraw(preview, drawConfig, createSeededRandom(seed));
    setDrawAudit(run.audit);
    setDrawAuditMode(mode);
    setDrawPersistenceNote(
      run.status === "blocked"
        ? {
            tone: "warning",
            message: `${drawModeLabels[mode]} bloqué - ${run.blockedReason}`
          }
        : mode === "test"
          ? {
              tone: "info",
              message:
                drawStructureMode === "structured"
                  ? "Simulation structurée locale - aucun audit SQLite enregistré"
                  : "Simulation locale - aucun audit SQLite enregistré"
            }
          : null
    );
    setEvents((current) => [
      {
        id: `event_${seed}`,
        type: drawEventTypeForRun(mode, run.status),
        projectId: "project_poolaupot",
        seasonId: "season_ygo_2026",
        actorId: "user_creator",
        installationId: "install_local",
        occurredAt: run.audit.generatedAt,
        payload:
          run.status === "completed"
            ? { mode, structureMode: drawStructureMode, audit: run.audit }
            : { mode, structureMode: drawStructureMode, reason: run.blockedReason, audit: run.audit }
      },
      ...current
    ]);

    if (mode !== "official" || run.status !== "completed") {
      return;
    }

    const project = activeProject;

    if (!project) {
      setDrawPersistenceNote({
        tone: "warning",
        message: "Tirage officiel exécuté en mémoire - aucun projet local disponible"
      });
      return;
    }

    try {
      const result = await recordOfficialDraw(project.id, run.audit);
      if (result?.status === "recorded") {
        setDrawPersistenceNote({
          tone: "success",
          message: `Audit officiel SQLite enregistré - ${result.selectedCount} sélectionné(s)`
        });
        setSelectedOfficialDrawSnapshotId(result.snapshotId);
        await refreshPersistenceHealth();
      } else {
        setDrawPersistenceNote({
          tone: "warning",
          message: "Tirage officiel exécuté - stockage local indisponible dans ce runtime"
        });
      }
    } catch (error) {
      const rawMessage = error instanceof Error ? error.message : "erreur inconnue";
      const { summary, detail } = humanizeStorageError(rawMessage);
      setDrawPersistenceNote({
        tone: "danger",
        message: `Audit officiel non enregistré localement : ${summary}`,
        detail: detail ?? undefined
      });
    }
  }

  function handleTestDraw() {
    void runDraw("test");
  }

  function handleOfficialDraw() {
    void runDraw("official");
  }

  async function handleOpenDockWindow() {
    if (isTauriRuntime()) {
      const dockWindow = await WebviewWindow.getByLabel("dock");
      if (dockWindow) {
        await dockWindow.show();
        await dockWindow.setFocus();
      }
      return;
    }

    // Web-preview fallback -- opens a real second tab at the same hash
    // route so the Dock is actually reachable and testable without a
    // Tauri runtime, instead of silently no-op'ing like other
    // Tauri-only actions in this app.
    window.open(`${window.location.origin}${window.location.pathname}#/dock`, "_blank");
  }

  function handleControlRoomPrimaryAction(action: ControlRoomPrimaryAction) {
    switch (action) {
      case "open_participation":
        setParticipationOpen(true);
        return;
      case "close_participation":
        setParticipationOpen(false);
        return;
      case "run_official_draw":
        handleOfficialDraw();
        return;
      case "record_result": {
        const element = document.getElementById("matches");
        if (typeof element?.scrollIntoView === "function") {
          element.scrollIntoView({ behavior: "smooth", block: "start" });
        }
        return;
      }
    }
  }

  function handleSelectOfficialDraw(snapshotId: string) {
    setOpenedAuditExport(null);
    setSelectedOfficialDrawSnapshotId(snapshotId);
  }

  async function handleExportOfficialDrawAudit(snapshotId: string) {
    const project = activeProject;

    if (!project) {
      setDrawPersistenceNote({
        tone: "warning",
        message: "Export impossible - aucun projet local disponible"
      });
      return;
    }

    try {
      const result = await exportOfficialDrawAudit(project.id, snapshotId);

      if (result) {
        setDrawAuditExportSummary(result);
        setDrawPersistenceNote({
          tone: "success",
          message: `Audit officiel exporté - ${Math.ceil(result.bytes / 1024)} Ko`
        });
        await refreshPersistenceHealth();
      } else {
        setDrawPersistenceNote({
          tone: "warning",
          message: "Export d'audit indisponible dans ce runtime"
        });
      }
    } catch (error) {
      const rawMessage = error instanceof Error ? error.message : "erreur inconnue";
      const { summary, detail } = humanizeStorageError(rawMessage);
      setDrawPersistenceNote({
        tone: "danger",
        message: `Export d'audit impossible : ${summary}`,
        detail: detail ?? undefined
      });
    }
  }

  async function handleOpenOfficialDrawAuditExport(fileName: string) {
    try {
      const result = await readOfficialDrawAuditExport(fileName);

      if (result) {
        setOpenedAuditExport(result);
        setSelectedOfficialDrawSnapshotId(null);
        setDrawPersistenceNote({
          tone: "info",
          message: `Audit exporté ouvert en lecture seule - ${result.selectedCount} sélectionné(s)`
        });
      } else {
        setDrawPersistenceNote({
          tone: "warning",
          message: "Ouverture d'audit indisponible dans ce runtime"
        });
      }
    } catch (error) {
      const rawMessage = error instanceof Error ? error.message : "erreur inconnue";
      const { summary, detail } = humanizeStorageError(rawMessage);
      setDrawPersistenceNote({
        tone: "danger",
        message: `Ouverture d'audit impossible : ${summary}`,
        detail: detail ?? undefined
      });
    }
  }

  function handleArmAutomationExecutionPlan() {
    if (automationExecutionPlan.status === "ready") {
      const run = createAutomationRun(automationExecutionPlan);
      setAutomationRun(run);
      setAutomationRunNote(formatAutomationRunNote(run));
      return;
    }

    setAutomationRun(null);

    if (automationExecutionPlan.status === "blocked") {
      setAutomationRunNote(
        `${automationExecutionPlan.blockedRuleIds.length} règle(s) bloquent le plan`
      );
      return;
    }

    setAutomationRunNote("Aucune règle active pour ce déclencheur");
  }

  // UX-R12: obs.rs already had a working connect/authenticate handshake
  // (check_obs_connection); this reuses it to also list real scenes/sources
  // (fetch_obs_scene_catalog) instead of only checking connectivity. Falls
  // back to the mock catalog only in web-preview (no Tauri backend exists to
  // reach OBS through there at all) or when OBS itself rejects the
  // connection -- an honest "OBS déconnecté" state, not a silent mock swap.
  async function handleSyncObsCatalog() {
    setObsCatalogNote("Connexion à OBS…");

    try {
      const entries = await fetchObsSceneCatalog();

      if (!entries) {
        const snapshot = buildMockObsCatalogSnapshot();
        setObsCatalogSnapshot(snapshot);
        setObsCatalogConnection({ mode: "mock", connected: true, lastError: null });
        setObsCatalogNote(
          `Indisponible en prévisualisation web · ${snapshot.scenes.length} scène(s) mock synchronisée(s)`
        );
        return;
      }

      const snapshot: ObsCatalogSnapshot = {
        mode: "live",
        fetchedAt: new Date().toISOString(),
        scenes: entries
      };
      setObsCatalogSnapshot(snapshot);
      setObsCatalogConnection({ mode: "live", connected: true, lastError: null });
      setObsCatalogNote(`${snapshot.scenes.length} scène(s) OBS synchronisée(s) en direct`);
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      setObsCatalogConnection((current) => ({ ...current, mode: "live", connected: false, lastError: message }));
      setObsCatalogNote(`Connexion OBS impossible : ${message}`);
    }
  }

  function handleAutomationRunStepDecision(stepId: string, decision: AutomationRunDecision) {
    if (!automationRun) {
      return;
    }

    const nextRun = decideAutomationRunStep(automationRun, stepId, decision);
    setAutomationRun(nextRun);

    if (nextRun !== automationRun) {
      setAutomationRunNote(formatAutomationRunNote(nextRun));
    }
  }

  function handleCreateAutomationDispatchBatch() {
    setAutomationDispatchBatch(createAutomationDispatchBatch(automationDispatchPlan));
  }

  function handleDiceRoll() {
    const seed = createEntropySeed("poolaupot-dice");

    try {
      const audit = rollDiceExpression(diceExpression, createSeededRandom(seed));
      setDiceAudit(audit);
      setDrawPersistenceNote({
        tone: "info",
        message: `Dés ${audit.expression} = ${audit.total}`
      });
      setEvents((current) => [
        {
          id: `event_${seed}`,
          type: "dice.rolled",
          projectId: "project_poolaupot",
          seasonId: "season_ygo_2026",
          actorId: "user_creator",
          installationId: "install_local",
          occurredAt: audit.rolledAt,
          payload: audit
        },
        ...current
      ]);
    } catch (error) {
      const rawMessage = error instanceof Error ? error.message : "erreur inconnue";
      const { summary, detail } = humanizeStorageError(rawMessage);
      setDrawPersistenceNote({
        tone: "danger",
        message: `Expression de dés invalide : ${summary}`,
        detail: detail ?? undefined
      });
    }
  }

  const selectedNames =
    drawAudit?.selectedParticipantIds.map(
      (participantId) => participantNamesById.get(participantId) ?? participantId
    ) ?? [];
  const structuredDrawBlocks: StructuredDrawBlockView[] =
    drawAudit?.structuredPlan?.blocks.map((block) => ({
      id: block.id,
      label: block.label,
      selectedNames: block.selectedParticipantIds.map(
        (participantId) => participantNamesById.get(participantId) ?? participantId
      )
    })) ?? [];

  if (wizardOpen) {
    return (
      <ProjectCreationWizard
        onCancel={() => setWizardOpen(false)}
        onProjectCreated={(projectId) => {
          setWizardOpen(false);
          setHubVisible(false);
          setWorkspaceView("control");
          void refreshPersistenceHealth(projectId);
        }}
      />
    );
  }

  if (hubVisible) {
    return (
      <ProjectHub
        localProjects={localProjects}
        localExports={localExports}
        onOpenProject={(projectId) => {
          void refreshPersistenceHealth(projectId);
          setWorkspaceView("control");
          setHubVisible(false);
        }}
        onExploreDemo={async () => {
          await handleSeedLocalProject();
          setWorkspaceView("control");
          setHubVisible(false);
        }}
        onImportExport={async (fileName) => {
          await handleImportLocalExport(fileName);
          setWorkspaceView("control");
          setHubVisible(false);
        }}
        onCreateProject={() => setWizardOpen(true)}
        onJoinProject={() => {
          setHubVisible(false);
          // "Rejoindre un projet" reuses SyncPanel, which now lives in the
          // Administration space (UX-R5) instead of the Control Room.
          setWorkspaceView("admin");
          setPendingScrollTarget("settings");
        }}
      />
    );
  }

  return (
    <main className="app-shell">
      <aside className="sidebar" aria-label="Navigation principale">
        <button
          type="button"
          className="brand-mark"
          aria-label="Retour au Project Hub"
          title="Retour au Project Hub"
          onClick={() => {
            setHubVisible(true);
            setWorkspaceView("control");
          }}
        >
          PP
        </button>
        <div className="workspace-switch" aria-label="Espace de travail" role="tablist">
          <button
            type="button"
            role="tab"
            aria-selected={workspaceView === "control"}
            className={workspaceView === "control" ? "selected" : ""}
            title="Control Room"
            aria-label="Control Room"
            onClick={() => setWorkspaceView("control")}
          >
            <Activity size={18} />
            <span className="sr-only">Control Room</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={workspaceView === "admin"}
            className={workspaceView === "admin" ? "selected" : ""}
            title="Administration"
            aria-label="Administration"
            onClick={() => setWorkspaceView("admin")}
          >
            <Settings size={18} />
            <span className="sr-only">Administration</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={workspaceView === "tools"}
            className={workspaceView === "tools" ? "selected" : ""}
            title="Outils"
            aria-label="Outils"
            onClick={() => setWorkspaceView("tools")}
          >
            <Wrench size={18} />
            <span className="sr-only">Outils</span>
          </button>
        </div>
        {workspaceView === "control" ? (
          <button
            type="button"
            className="workspace-switch-secondary"
            title="Ouvrir le Dock (fenêtre séparée pour OBS)"
            aria-label="Ouvrir le Dock"
            onClick={() => void handleOpenDockWindow()}
          >
            <Eye size={18} />
            <span className="sr-only">Ouvrir le Dock</span>
          </button>
        ) : null}
        {workspaceView === "control" ? (
          <nav className="sidebar-nav" aria-label="Panneaux du Control Room">
            <button
              type="button"
              className={controlRoomFocus === "overview" ? "selected" : ""}
              aria-label="Vue d'ensemble"
              aria-current={controlRoomFocus === "overview"}
              title="Vue d'ensemble -- tous les panneaux"
              onClick={() => setControlRoomFocus("overview")}
            >
              <LayoutGrid size={20} />
            </button>
            <button
              type="button"
              className={controlRoomFocus === "overview" ? "selected" : ""}
              aria-label="Dock"
              title="Dock -- toujours visible en haut du Control Room"
              onClick={() => setControlRoomFocus("overview")}
            >
              <Activity size={20} />
            </button>
            <button
              type="button"
              className={controlRoomFocus === "participants" ? "selected" : ""}
              aria-label="Participants"
              aria-current={controlRoomFocus === "participants"}
              onClick={() => setControlRoomFocus("participants")}
            >
              <Users size={20} />
            </button>
            <button
              type="button"
              className={controlRoomFocus === "draw" ? "selected" : ""}
              aria-label="Tirages"
              aria-current={controlRoomFocus === "draw"}
              onClick={() => setControlRoomFocus("draw")}
            >
              <Shuffle size={20} />
            </button>
            <button
              type="button"
              className={controlRoomFocus === "duel" ? "selected" : ""}
              aria-label="Duel"
              aria-current={controlRoomFocus === "duel"}
              onClick={() => setControlRoomFocus("duel")}
            >
              <Dice5 size={20} />
            </button>
            <button
              type="button"
              className={controlRoomFocus === "matches" ? "selected" : ""}
              aria-label="Matchs"
              aria-current={controlRoomFocus === "matches"}
              onClick={() => setControlRoomFocus("matches")}
            >
              <ClipboardList size={20} />
            </button>
            {chatEnabled ? (
              <button
                type="button"
                className={controlRoomFocus === "chat" ? "selected" : ""}
                aria-label="Chat"
                aria-current={controlRoomFocus === "chat"}
                onClick={() => setControlRoomFocus("chat")}
              >
                <MessageSquare size={20} />
              </button>
            ) : null}
            <button
              type="button"
              className={controlRoomFocus === "automation" ? "selected" : ""}
              aria-label="Automation"
              aria-current={controlRoomFocus === "automation"}
              onClick={() => setControlRoomFocus("automation")}
            >
              <Settings size={20} />
            </button>
            <button
              type="button"
              className={controlRoomFocus === "leaderboard" ? "selected" : ""}
              aria-label="Classement"
              aria-current={controlRoomFocus === "leaderboard"}
              onClick={() => setControlRoomFocus("leaderboard")}
            >
              <Trophy size={20} />
            </button>
            <button
              type="button"
              className={controlRoomFocus === "audit" ? "selected" : ""}
              aria-label="Audit"
              aria-current={controlRoomFocus === "audit"}
              onClick={() => setControlRoomFocus("audit")}
            >
              <Eye size={20} />
            </button>
          </nav>
        ) : null}
      </aside>

      <section className="workspace">
        <header className="topbar">
          <div>
            <p className="eyebrow">PoolAuPot</p>
            <h1>{initialProject.seasonName}</h1>
          </div>
          <HealthStrip
            persistenceHealth={persistenceHealth}
            chatIntegrations={chatIntegrations}
            obsCatalogHealth={obsCatalogHealth}
            projectReadinessReport={projectReadinessReport}
          />
        </header>

        {workspaceView === "control" ? (
          <ControlRoomStateBanner
            derivation={controlRoomStateDerivation}
            onPrimaryAction={handleControlRoomPrimaryAction}
          />
        ) : null}

        {workspaceView === "control" ? (
          <div className={`panic-control ${panicActive ? "active" : ""}`}>
            {panicActive ? (
              <>
                <Siren size={18} aria-hidden="true" />
                <span>
                  Automatisations externes suspendues — les commandes venues de l&apos;API locale
                  (Streamer.bot, Mix It Up, scripts) sont refusées.
                </span>
                <button
                  type="button"
                  className="compact-command primary-soft"
                  onClick={() => void handleDeactivatePanicMode()}
                  title="Reprendre les automatisations externes"
                  aria-label="Reprendre les automatisations externes"
                >
                  <Play size={16} />
                  Reprendre
                </button>
              </>
            ) : (
              <button
                type="button"
                className="compact-command danger"
                onClick={() => void handleActivatePanicMode()}
                title="PANIC — suspendre les automatisations externes"
                aria-label="PANIC — suspendre les automatisations externes"
              >
                <Siren size={16} />
                PANIC
              </button>
            )}
            {panicMutation ? <span className="panic-note">{panicMutation}</span> : null}
          </div>
        ) : null}

        {workspaceView === "control" && migrationNoticeVisible ? (
          <div className="migration-notice" role="status">
            <Wrench size={16} aria-hidden="true" />
            <span>
              Configuration initiale déduite pour ce projet existant à partir de son usage réel —
              vérifiez-la dans Administration.
            </span>
            <button
              type="button"
              className="compact-command primary-soft"
              onClick={() => {
                setWorkspaceView("admin");
                setPendingScrollTarget("feature-manifest");
                setMigrationNoticeVisible(false);
              }}
            >
              Vérifier
            </button>
            <button
              type="button"
              className="link-button"
              onClick={() => setMigrationNoticeVisible(false)}
            >
              Ignorer
            </button>
          </div>
        ) : null}

        {workspaceView === "control" && identityLinkRequests.length > 0 ? (
          <IdentityAlertBanner
            requests={identityLinkRequests}
            onResolve={handleResolveIdentityLinkRequest}
          />
        ) : null}

        {workspaceView === "control" && localApiActivity.length > 0 ? (
          <div className="local-api-activity" aria-label="Activité de l'API locale">
            <Wrench size={16} aria-hidden="true" />
            <span>
              {localApiActivity.length} commande(s) reçue(s) via l&apos;API locale :{" "}
              {localApiActivity.map((event) => event.endpoint).join(", ")}
            </span>
            <button type="button" className="link-button" onClick={() => setLocalApiActivity([])}>
              Effacer
            </button>
          </div>
        ) : null}

        {workspaceView === "control" ? (
        <section className="dock" id="dock" aria-label="Dock stream">
          <div className="dock-metric">
            <span className="metric-value">{drawConfig.queueParticipantIds.length}</span>
            <span className="metric-label">en file</span>
          </div>
          <div className="dock-metric">
            <span className="metric-value">{preview.eligibleCount}</span>
            <span className="metric-label">éligibles</span>
          </div>
          <div className="dock-actions">
            <button
              className="icon-command"
              type="button"
              title={isParticipationOpen ? "Fermer la participation" : "Ouvrir la participation"}
              aria-label={isParticipationOpen ? "Fermer la participation" : "Ouvrir la participation"}
              onClick={() => setParticipationOpen((value) => !value)}
            >
              {isParticipationOpen ? <Pause size={18} /> : <Play size={18} />}
              <span>{isParticipationOpen ? "Fermer" : "Ouvrir"}</span>
            </button>
            <button
              className="icon-command"
              type="button"
              title="Simuler un tirage"
              aria-label="Simuler un tirage"
              onClick={handleTestDraw}
            >
              <Shuffle size={18} />
              <span>Tester</span>
            </button>
            <button
              className="icon-command primary"
              type="button"
              title={
                activeProject
                  ? "Lancer un tirage officiel"
                  : "Projet local requis pour un tirage officiel"
              }
              aria-label="Lancer un tirage officiel"
              onClick={handleOfficialDraw}
              disabled={!activeProject}
            >
              <Save size={18} />
              <span>Officiel</span>
            </button>
            {diceEnabled ? (
              <button
                className="icon-command"
                type="button"
                title="Lancer les dés"
                aria-label="Lancer les dés"
                onClick={handleDiceRoll}
              >
                <Dice5 size={18} />
                <span>Dés</span>
              </button>
            ) : null}
          </div>
          <div className={`dock-state ${isParticipationOpen ? "open" : "closed"}`}>
            {isParticipationOpen ? <Wifi size={18} /> : <WifiOff size={18} />}
            <span>{isParticipationOpen ? "Participation ouverte" : "Participation fermée"}</span>
          </div>
        </section>
        ) : null}

        {workspaceView === "admin" ? (
        <section className="dashboard-grid admin-grid">
          <FeatureManifestPanel
            manifest={featureManifest}
            hasActiveProject={Boolean(activeProject)}
            mutation={featureManifestMutation}
            onSave={(manifest) => void handleUpdateFeatureManifest(manifest)}
          />
          <SetupAssistant
            setupType={setupType}
            sources={sources}
            persistenceHealth={persistenceHealth}
            seedSummary={seedSummary}
            localProjects={localProjects}
            localExports={localExports}
            exportSummary={exportSummary}
            importSummary={importSummary}
            projectReadinessReport={projectReadinessReport}
            leaderboard={leaderboard}
            onSetupTypeChange={setSetupType}
            onToggleSource={toggleSource}
            onSeedLocalProject={handleSeedLocalProject}
            onExportLocalProject={handleExportLocalProject}
            onImportLocalExport={handleImportLocalExport}
            onProjectCreatedFromTemplate={(projectId) => void refreshPersistenceHealth(projectId)}
          />
        </section>
        ) : null}

        {workspaceView === "tools" ? (
        <section className="dashboard-grid admin-grid">
          <DiagnosticsPanel />
        </section>
        ) : null}

        {workspaceView === "control" && controlRoomFocus !== "overview" ? (
          <div className="control-room-focus-bar">
            <span>Vue focalisée : {controlRoomPanelLabels[controlRoomFocus]}</span>
            <button
              type="button"
              className="link-button"
              onClick={() => setControlRoomFocus("overview")}
            >
              <LayoutGrid size={14} aria-hidden="true" />
              Vue d&apos;ensemble
            </button>
          </div>
        ) : null}

        {workspaceView === "control" ? (
        <section className={`dashboard-grid ${controlRoomFocus !== "overview" ? "single-panel" : ""}`}>
          {controlRoomFocus === "overview" || controlRoomFocus === "draw" ? (
          <DrawWorkbench
            preview={preview}
            drawConfig={drawConfig}
            drawStructureMode={drawStructureMode}
            structuredDrawPlanId={structuredDrawPlanId}
            structuredDrawPlans={structuredDrawPlans}
            structuredDrawBlocks={structuredDrawBlocks}
            drawAudit={drawAudit}
            drawAuditMode={drawAuditMode}
            drawPersistenceNote={drawPersistenceNote}
            drawAuditExportSummary={drawAuditExportSummary}
            selectedNames={selectedNames}
            officialDrawHistory={officialDrawHistory}
            localAuditExports={localAuditExports}
            selectedReplayItem={selectedReplayItem}
            diceExpression={diceExpression}
            diceExpressionPresets={diceExpressionPresets}
            diceAudit={diceAudit}
            onConfigChange={setDrawConfig}
            onDiceExpressionChange={setDiceExpression}
            onRollDice={handleDiceRoll}
            onRunTestDraw={handleTestDraw}
            onRunOfficialDraw={handleOfficialDraw}
            onDrawStructureModeChange={setDrawStructureMode}
            onStructuredDrawPlanChange={setStructuredDrawPlanId}
            onExportOfficialDrawAudit={(snapshotId) => {
              void handleExportOfficialDrawAudit(snapshotId);
            }}
            onOpenOfficialDrawAuditExport={(fileName) => {
              void handleOpenOfficialDrawAuditExport(fileName);
            }}
            onSelectOfficialDraw={handleSelectOfficialDraw}
            canRecordOfficialDraw={Boolean(activeProject)}
            diceEnabled={diceEnabled}
          />
          ) : null}
          {controlRoomFocus === "overview" || controlRoomFocus === "duel" ? (
          <DuelWorkflowPanel projectId={activeProject?.id ?? null} />
          ) : null}
          {controlRoomFocus === "overview" || controlRoomFocus === "participants" ? (
          <ParticipantPanel
            participants={participants}
            localParticipants={localParticipants}
            localProject={activeProject}
            identityLinkRequests={identityLinkRequests}
            identityPlatform={identityPlatform}
            identityDisplayName={identityDisplayName}
            identityStableId={identityStableId}
            normalizationSettings={normalizationSettings}
            normalizationSeparatorsText={normalizationSeparatorsText}
            manualParticipantName={manualParticipantName}
            participantCsvText={participantCsvText}
            participantCsvPreview={participantCsvPreview}
            participantCsvImportSummary={participantCsvImportSummary}
            participantDraftNames={participantDraftNames}
            participantMutation={participantMutation}
            onManualParticipantNameChange={setManualParticipantName}
            onParticipantCsvTextChange={(value) => {
              setParticipantCsvText(value);
              setParticipantCsvPreview(null);
              setParticipantCsvImportSummary(null);
            }}
            onParticipantDraftNameChange={(participantId, value) =>
              setParticipantDraftNames((current) => ({ ...current, [participantId]: value }))
            }
            onIdentityPlatformChange={setIdentityPlatform}
            onIdentityDisplayNameChange={setIdentityDisplayName}
            onIdentityStableIdChange={setIdentityStableId}
            onNormalizationSettingsChange={setNormalizationSettings}
            onNormalizationSeparatorsTextChange={setNormalizationSeparatorsText}
            onUpdateNormalizationSettings={handleUpdateNormalizationSettings}
            onCreateManualParticipant={handleCreateManualParticipant}
            onPreviewParticipantCsv={handlePreviewParticipantCsv}
            onImportParticipantCsv={handleImportParticipantCsv}
            onRollbackParticipantCsvImport={handleRollbackParticipantCsvImport}
            onRequestIdentityLink={handleRequestIdentityLink}
            onResolveIdentityLinkRequest={handleResolveIdentityLinkRequest}
            onUpdateParticipantStatus={handleUpdateParticipantStatus}
            onRenameParticipant={handleRenameParticipant}
            onDeleteOrArchiveParticipant={handleDeleteOrArchiveParticipant}
            projectSeasons={projectSeasons}
            activeBanEvents={activeBanEvents}
            banMutation={banMutation}
            onBanParticipant={(participantId, scope, seasonId) =>
              void handleBanParticipant(participantId, scope, seasonId)
            }
            onLiftParticipantBan={(banEventId) => void handleLiftParticipantBan(banEventId)}
            onJoinParticipant={(participantId) => void handleJoinParticipant(participantId)}
            onSuspendParticipant={(participantId, penaltyPoints) =>
              void handleSuspendParticipant(participantId, penaltyPoints)
            }
          />
          ) : null}
          {controlRoomFocus === "overview" || controlRoomFocus === "matches" ? (
          <MatchPanel
            matches={localMatches}
            localProject={activeProject}
            matchMutation={matchMutation}
            eligibleParticipants={localParticipants}
            onRecordMatchResult={handleRecordMatchResult}
            onUndoMatchResult={handleUndoMatchResult}
            onReplaceMatchParticipant={handleReplaceMatchParticipant}
          />
          ) : null}
          {chatEnabled && (controlRoomFocus === "overview" || controlRoomFocus === "chat") ? (
            <ChatCommandPanel
              platform={chatPlatform}
              authorDisplayName={chatAuthorDisplayName}
              stablePlatformId={chatStablePlatformId}
              text={chatText}
              commandLog={chatCommandLog}
              queueEntries={localQueueEntries}
              chatIntegrations={chatIntegrations}
              mutation={chatMutation}
              scenarios={mockChatScenarios}
              onPlatformChange={setChatPlatform}
              onAuthorDisplayNameChange={setChatAuthorDisplayName}
              onStablePlatformIdChange={setChatStablePlatformId}
              onTextChange={setChatText}
              onUseScenario={handleUseMockChatScenario}
              onParseMessage={handleParseChatMessage}
            />
          ) : null}
          {controlRoomFocus === "overview" || controlRoomFocus === "automation" ? (
          <AutomationPanel
            rules={automationRules}
            rulesSummary={automationRulesSummary}
            rulesMutation={automationRulesMutation}
            rulesDirty={automationRulesDirty}
            validation={automationValidation}
            executionPlan={automationExecutionPlan}
            selectedTrigger={selectedAutomationTrigger}
            obsCatalogHealth={obsCatalogHealth}
            obsCatalogSnapshot={obsCatalogSnapshot}
            obsCatalogNote={obsCatalogNote}
            run={automationRun}
            runEffects={automationRunEffects}
            dispatchPlan={automationDispatchPlan}
            dispatchBatch={automationDispatchBatch}
            readinessReport={automationReadinessReport}
            runNote={automationRunNote}
            mediaEnabled={automationMediaEnabled}
            reducedMotion={automationReducedMotion}
            onSelectedTriggerChange={setSelectedAutomationTrigger}
            onMediaEnabledChange={setAutomationMediaEnabled}
            onReducedMotionChange={setAutomationReducedMotion}
            onSaveRules={handleSaveAutomationRules}
            onResetRules={handleResetAutomationRules}
            onRuleEnabledChange={handleAutomationRuleEnabledChange}
            onRuleTriggerChange={handleAutomationRuleTriggerChange}
            onSyncObsCatalog={handleSyncObsCatalog}
            onArmExecutionPlan={handleArmAutomationExecutionPlan}
            onCreateDispatchBatch={handleCreateAutomationDispatchBatch}
            onStepDecision={handleAutomationRunStepDecision}
            obsEnabled={obsEnabled}
          />
          ) : null}
          {controlRoomFocus === "overview" || controlRoomFocus === "leaderboard" ? (
          <LeaderboardPanel
            rows={leaderboard}
            settings={leaderboardSettings}
            localProject={activeProject}
            leaderboardMutation={leaderboardMutation}
            variant={leaderboardVariant}
            onTieBreakerChange={handleUpdateLeaderboardTieBreaker}
            onVariantChange={setLeaderboardVariant}
          />
          ) : null}
          {controlRoomFocus === "overview" || controlRoomFocus === "audit" ? (
          <ActivityPanel events={events} />
          ) : null}
        </section>
        ) : null}
      </section>
    </main>
  );
}

interface ControlRoomStateBannerProps {
  derivation: ControlRoomStateDerivation;
  onPrimaryAction(action: ControlRoomPrimaryAction): void;
}

// UX-R6: the Control Room's single dominant action (§72 of the mission)
// -- one state, one label, one button. See src/domain/controlRoomState.ts
// for how the state itself is derived.
function ControlRoomStateBanner({ derivation, onPrimaryAction }: ControlRoomStateBannerProps) {
  return (
    <section
      className={`control-room-state ${derivation.state}`}
      aria-label="État de la session"
    >
      <div>
        <span className="metric-label">{derivation.label}</span>
        <strong>{derivation.detail}</strong>
      </div>
      <button
        type="button"
        className="primary-command"
        onClick={() => onPrimaryAction(derivation.primaryAction)}
      >
        {derivation.primaryActionLabel}
      </button>
    </section>
  );
}

interface IdentityAlertBannerProps {
  requests: IdentityLinkRequestSummary[];
  onResolve(requestId: string, decision: "approve" | "reject"): void;
}

// UX-R10: identity-link decisions already existed one click away
// (ParticipantPanel's inline approve/reject), but nothing surfaced them
// above the fold in the Control Room -- an organizer running a live
// session had to remember to scroll down to Participants to notice a
// pending request. This puts the same one-click actions where the
// operator is actually looking.
function IdentityAlertBanner({ requests, onResolve }: IdentityAlertBannerProps) {
  return (
    <section className="identity-alert-banner" aria-label="Décisions d'identité en attente">
      <div className="identity-alert-heading">
        <AlertTriangle size={18} aria-hidden="true" />
        <span>
          {requests.length} décision{requests.length > 1 ? "s" : ""} d'identité en attente
        </span>
      </div>
      <ul>
        {requests.map((request) => (
          <li key={request.id}>
            <span>
              <strong>{request.displayName}</strong> ({identityPlatformLabels[request.platform]}) →{" "}
              {request.participantDisplayName}
            </span>
            <div className="identity-alert-actions">
              <button
                type="button"
                className="icon-only-command approve"
                onClick={() => onResolve(request.id, "approve")}
                title={`Valider ${request.displayName}`}
                aria-label={`Valider ${request.displayName}`}
              >
                <CheckCircle2 size={16} />
              </button>
              <button
                type="button"
                className="icon-only-command danger"
                onClick={() => onResolve(request.id, "reject")}
                title={`Rejeter ${request.displayName}`}
                aria-label={`Rejeter ${request.displayName}`}
              >
                <XCircle size={16} />
              </button>
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}

function HealthStrip({
  persistenceHealth,
  chatIntegrations,
  obsCatalogHealth,
  projectReadinessReport
}: {
  persistenceHealth: PersistenceHealth;
  chatIntegrations: ChatIntegrationHealth[];
  obsCatalogHealth: ObsCatalogHealth;
  projectReadinessReport: ProjectReadinessReport;
}) {
  const sqliteState = persistenceHealth.available
    ? "online"
    : persistenceHealth.mode === "checking"
      ? "pending"
      : "offline";

  return (
    <div className="health-strip" aria-label="État des intégrations">
      {chatIntegrations.map((integration) => (
        <span
          className={`health-chip ${chatIntegrationChipClass(integration.state)}`}
          key={integration.platform}
          title={chatIntegrationDetail(integration)}
        >
          <Cable size={16} />
          {chatPlatformLabels[integration.platform]} {chatIntegrationStateLabels[integration.state]}
        </span>
      ))}
      <span
        className={`health-chip ${obsCatalogChipClass(obsCatalogHealth.state)}`}
        title={obsCatalogDetail(obsCatalogHealth)}
      >
        <AlertTriangle size={16} />
        OBS {obsCatalogStateLabels[obsCatalogHealth.state]}
      </span>
      <span className="health-chip online">
        <GitBranch size={16} />
        Sync
      </span>
      <span
        className={`health-chip ${projectReadinessChipClass(projectReadinessReport.status)}`}
        title={projectReadinessDetail(projectReadinessReport)}
      >
        <CheckCircle2 size={16} />
        Pré-live {projectReadinessStatusLabels[projectReadinessReport.status]}
      </span>
      <span className={`health-chip ${sqliteState}`}>
        <Database size={16} />
        SQLite {persistenceHealth.available ? `v${persistenceHealth.schemaVersion}` : ""}
      </span>
    </div>
  );
}

function projectReadinessChipClass(status: ProjectReadinessReport["status"]): string {
  if (status === "ready") {
    return "online";
  }

  if (status === "attention") {
    return "pending";
  }

  return "offline";
}

function obsCatalogChipClass(state: ObsCatalogHealth["state"]): string {
  if (state === "connected") {
    return "online";
  }

  if (state === "mock") {
    return "mock";
  }

  if (state === "stale") {
    return "pending";
  }

  return "offline";
}

function chatIntegrationChipClass(state: ChatIntegrationState): string {
  if (state === "connected") {
    return "online";
  }

  if (state === "mock") {
    return "mock";
  }

  if (state === "permission-missing") {
    return "pending";
  }

  return "offline";
}

function chatIntegrationDetail(integration: ChatIntegrationHealth): string {
  if (integration.state === "disabled") {
    return "Source désactivée";
  }

  const missing =
    integration.missingPermissions.length > 0
      ? `Permissions live: ${integration.missingPermissions.join(", ")}`
      : "Permissions live prêtes";

  if (integration.state === "mock") {
    return `Mock local actif · Live déconnecté · ${missing}`;
  }

  if (integration.state === "connected") {
    return "Live connecté";
  }

  if (integration.state === "permission-missing") {
    return missing;
  }

  return `Live déconnecté · ${missing}`;
}

function obsCatalogDetail(health: ObsCatalogHealth): string {
  const counts = `${health.sceneCount} scène(s) · ${health.sourceCount} source(s)`;

  if (!health.canValidateScenes) {
    return "Catalogue OBS non synchronisé";
  }

  if (health.state === "error") {
    return `Erreur OBS · dernier catalogue conservé · ${counts}`;
  }

  if (health.state === "mock") {
    return `Catalogue mock synchronisé · ${counts}`;
  }

  if (health.state === "stale") {
    return `Catalogue à resynchroniser · ${counts}`;
  }

  if (health.state === "connected") {
    return `Catalogue live synchronisé · ${counts}`;
  }

  return `OBS déconnecté · catalogue local conservé · ${counts}`;
}

function projectReadinessDetail(report: ProjectReadinessReport): string {
  return `${report.readyCount}/${report.checks.length} OK · ${report.warningCount} alerte(s) · ${report.pendingCount} à faire · ${report.blockedCount} bloqué(s)`;
}

interface ProjectHubProps {
  localProjects: ProjectSummary[];
  localExports: LocalExportSummary[];
  onOpenProject(projectId: string): void;
  onExploreDemo(): Promise<void>;
  onImportExport(fileName: string): Promise<void>;
  onCreateProject(): void;
  onJoinProject(): void;
}

// Launch gate (docs/ux-corrective-roadmap.md UX-R2): the app opens here,
// never straight onto the operational screen. Deliberately shows nothing
// about how the project is stored -- no SQLite, no tokens, no mocks.
// "Créer un projet" opens the real wizard (UX-R3, ProjectCreationWizard
// below) rather than a placeholder.
export function ProjectHub({
  localProjects,
  localExports,
  onOpenProject,
  onExploreDemo,
  onImportExport,
  onCreateProject,
  onJoinProject
}: ProjectHubProps) {
  const [busyAction, setBusyAction] = useState<"demo" | "import" | null>(null);
  const [importingFileName, setImportingFileName] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  async function handleExploreDemo() {
    setBusyAction("demo");
    setActionError(null);

    try {
      await onExploreDemo();
    } catch (error) {
      setActionError(error instanceof Error ? error.message : String(error));
    } finally {
      setBusyAction(null);
    }
  }

  async function handleImport(fileName: string) {
    setBusyAction("import");
    setImportingFileName(fileName);
    setActionError(null);

    try {
      await onImportExport(fileName);
    } catch (error) {
      setActionError(error instanceof Error ? error.message : String(error));
    } finally {
      setBusyAction(null);
      setImportingFileName(null);
    }
  }

  return (
    <div className="project-hub">
      <div className="project-hub-card">
        <div className="project-hub-brand">
          <div className="project-hub-brand-mark" aria-hidden="true">
            PP
          </div>
          <h1>PoolAuPot</h1>
        </div>

        <section className="project-hub-section" aria-label="Mes projets">
          <h2 className="project-hub-section-title">Mes projets</h2>
          {localProjects.length === 0 ? (
            <p className="project-hub-empty">
              Aucun projet pour l&apos;instant. Explorez la démonstration ou importez un projet
              existant ci-dessous.
            </p>
          ) : (
            <div className="project-hub-list">
              {localProjects.map((project) => (
                <div className="project-hub-row" key={project.id}>
                  <div className="project-hub-row-info">
                    <strong>{project.name}</strong>
                    <small>
                      Dernière activité :{" "}
                      {new Date(project.updatedAt).toLocaleDateString("fr-FR", {
                        day: "numeric",
                        month: "long",
                        year: "numeric"
                      })}
                    </small>
                  </div>
                  <button
                    type="button"
                    className="compact-command primary-soft"
                    onClick={() => onOpenProject(project.id)}
                  >
                    Ouvrir
                  </button>
                </div>
              ))}
            </div>
          )}
        </section>

        <hr className="project-hub-divider" />

        <section className="project-hub-section" aria-label="Actions">
          <div className="project-hub-actions">
            <button
              type="button"
              className="compact-command primary-soft"
              disabled={busyAction === "demo"}
              onClick={() => void handleExploreDemo()}
            >
              <Trophy size={16} aria-hidden="true" />
              {busyAction === "demo"
                ? "Préparation…"
                : "Explorer un projet de démonstration"}
            </button>
            <button type="button" className="compact-command" onClick={onCreateProject}>
              <Plus size={16} aria-hidden="true" />
              Créer un projet
            </button>
            <button type="button" className="compact-command" onClick={onJoinProject}>
              <LogIn size={16} aria-hidden="true" />
              Rejoindre un projet
            </button>
          </div>
        </section>

        {localExports.length > 0 ? (
          <section className="project-hub-section" aria-label="Importer un projet">
            <h2 className="project-hub-section-title">Importer</h2>
            <div className="project-hub-import-list">
              {localExports.map((exportItem) => (
                <div className="project-hub-import-row" key={exportItem.fileName}>
                  <small>{exportItem.fileName}</small>
                  <button
                    type="button"
                    className="compact-command"
                    disabled={busyAction === "import" && importingFileName === exportItem.fileName}
                    onClick={() => void handleImport(exportItem.fileName)}
                  >
                    <Upload size={16} aria-hidden="true" />
                    Importer
                  </button>
                </div>
              ))}
            </div>
          </section>
        ) : null}

        {actionError ? <small className="credential-test-error">{actionError}</small> : null}
      </div>
    </div>
  );
}

type WizardStepId =
  | "usage"
  | "identity"
  | "registration"
  | "chat"
  | "normalization"
  | "draws"
  | "extras"
  | "review";

interface WizardAnswers {
  presetId: string;
  projectName: string;
  seasonName: string;
  registration: RegistrationFeatures;
  caseSensitive: boolean;
  trimWhitespace: boolean;
  unicode: GameNameNormalizationSettings["unicode"];
  ignoredSeparatorsText: string;
  showAdvancedNormalization: boolean;
  draw: DrawFeatures;
  allowDrawSystemSwitch: boolean;
  secondaryDraws: boolean;
  chainedDraws: boolean;
  dice: boolean;
  obs: boolean;
  chatAutomation: boolean;
  externalAutomation: ExternalAutomationFeatures;
  synchronization: boolean;
  seasons: boolean;
  publicLeaderboard: boolean;
  queue: boolean;
}

const noDrawSystems: DrawFeatures = {
  weighted: false,
  weightedStructured: false,
  bracket: false,
  swiss: false,
  roundRobin: false,
  doubleRoundRobin: false,
  singleElimination: false,
  doubleElimination: false,
  pools: false,
  seeding: false,
  teams: false,
  draft: false
};

const defaultWizardAnswers: WizardAnswers = {
  presetId: "custom",
  projectName: "",
  seasonName: "Saison 1",
  registration: { manual: true, csv: true, twitch: false, youtube: false },
  caseSensitive: false,
  trimWhitespace: true,
  unicode: "NFKC",
  ignoredSeparatorsText: "",
  showAdvancedNormalization: false,
  draw: { ...noDrawSystems, weighted: true },
  allowDrawSystemSwitch: false,
  secondaryDraws: false,
  chainedDraws: false,
  dice: false,
  obs: false,
  chatAutomation: false,
  externalAutomation: { streamerBot: false, mixItUp: false },
  synchronization: false,
  seasons: true,
  publicLeaderboard: false,
  queue: true
};

// Presets are only ever *initial values* -- every field they set stays
// fully editable on every later step, matching the mission's "maximiser
// les possibilités tout en minimisant le nombre de questions" principle:
// a preset shortcuts the common case, it never forecloses the advanced
// one. Only three today (not the mission's full named list) -- each one
// needs real, considered defaults to be worth having, not just a label;
// more can be added the same way once there's a concrete need.
interface WizardPreset {
  id: string;
  label: string;
  description: string;
  answers: Partial<WizardAnswers>;
}

const wizardPresets: WizardPreset[] = [
  {
    id: "openChampionship",
    label: "Championnat ouvert",
    description:
      "Inscriptions permanentes, classement public, nouveaux participants bienvenus à tout moment. Correspond au cas d'usage Yu-Gi-Oh! (docs/ux-corrective-roadmap.md §15).",
    answers: {
      registration: { manual: true, csv: true, twitch: true, youtube: true },
      draw: { ...noDrawSystems, weighted: true, weightedStructured: true },
      secondaryDraws: true,
      seasons: true,
      publicLeaderboard: true,
      queue: true
    }
  },
  {
    id: "closedTournament",
    label: "Tournoi fermé",
    description:
      "Liste de participants fixée à l'avance par l'organisation, pas d'inscriptions en cours de tournoi.",
    answers: {
      registration: { manual: true, csv: true, twitch: false, youtube: false },
      draw: { ...noDrawSystems, weighted: true },
      queue: false,
      publicLeaderboard: false
    }
  },
  {
    id: "custom",
    label: "Configuration personnalisée",
    description: "Partez d'une base neutre et choisissez chaque option vous-même.",
    answers: {}
  }
];

const drawSystemOptions: { key: keyof DrawFeatures; label: string; implemented: boolean }[] = [
  { key: "weighted", label: "Tirage pondéré", implemented: true },
  { key: "weightedStructured", label: "Tirage pondéré structuré (par blocs)", implemented: true },
  { key: "bracket", label: "Bracket", implemented: false },
  { key: "swiss", label: "Système suisse", implemented: false },
  { key: "roundRobin", label: "Round-robin", implemented: false },
  { key: "doubleRoundRobin", label: "Round-robin double", implemented: false },
  { key: "singleElimination", label: "Élimination directe", implemented: false },
  { key: "doubleElimination", label: "Double élimination", implemented: false },
  { key: "pools", label: "Poules", implemented: false },
  { key: "seeding", label: "Seeding", implemented: false },
  { key: "teams", label: "Équipes", implemented: false },
  { key: "draft", label: "Draft", implemented: false }
];

// Requested after launch: hovering the info icon next to each draw system
// shows what it actually means, not just its name -- most of these have
// no real engine yet (see drawSystemOptions' implemented flag), so a
// concrete example matters even more for the ones that aren't buildable
// yet, to set the right expectation.
const drawSystemDetails: Record<keyof DrawFeatures, { description: string; example: string }> = {
  weighted: {
    description:
      "Tire aléatoirement des participants dans la file, en pondérant les chances selon des règles (ancienneté, cooldown, anti-répétition).",
    example: "Ex. : tirer 4 gagnants parmi 20 participants en file, sans reprendre les 3 derniers vainqueurs."
  },
  weightedStructured: {
    description:
      "Variante du tirage pondéré organisée en blocs successifs (principal, remplaçant, bonus...), chaque bloc ayant ses propres règles.",
    example: "Ex. : un bloc « Principal » de 3 places puis un bloc « Remplaçant » de 1 place, tirés séparément."
  },
  bracket: {
    description: "Élimination directe organisée en arbre : chaque défaite élimine le participant jusqu'à la finale.",
    example: "Ex. : 16 participants, 4 tours, un seul finaliste."
  },
  swiss: {
    description:
      "Chaque tour associe des participants au score proche, sans élimination, sur un nombre fixe de rondes.",
    example: "Ex. : 5 rondes, les meilleurs scores s'affrontent à chaque tour."
  },
  roundRobin: {
    description: "Chaque participant affronte tous les autres une seule fois.",
    example: "Ex. : 6 participants, 15 matchs au total."
  },
  doubleRoundRobin: {
    description: "Chaque participant affronte tous les autres deux fois (aller-retour).",
    example: "Ex. : 6 participants, 30 matchs au total."
  },
  singleElimination: {
    description: "Une défaite élimine directement le participant de la compétition.",
    example: "Ex. : 8 participants, 3 tours jusqu'à la finale."
  },
  doubleElimination: {
    description:
      "Chaque participant doit perdre deux fois pour être éliminé (bracket gagnants + bracket perdants).",
    example: "Ex. : 8 participants, un repêchage possible après une première défaite."
  },
  pools: {
    description:
      "Les participants sont répartis en poules, chacun affrontant les autres membres de sa poule avant une phase finale.",
    example: "Ex. : 16 participants en 4 poules de 4, les 2 premiers de chaque poule qualifiés."
  },
  seeding: {
    description:
      "Classement initial (têtes de série) utilisé pour organiser les tours suivants et éviter des rencontres précoces entre favoris.",
    example: "Ex. : les 4 meilleurs participants sont répartis dans des quarts de bracket différents."
  },
  teams: {
    description:
      "Les participants sont regroupés en équipes ; les tirages et résultats s'appliquent aux équipes plutôt qu'aux individus.",
    example: "Ex. : 4 équipes de 3 joueurs, un tirage désigne les équipes qui s'affrontent."
  },
  draft: {
    description: "Sélection successive de participants par les organisateurs ou capitaines, tour par tour.",
    example: "Ex. : chaque capitaine choisit un joueur à tour de rôle jusqu'à ce que toutes les équipes soient formées."
  }
};

function wizardVisibleSteps(answers: WizardAnswers): WizardStepId[] {
  const steps: WizardStepId[] = ["usage", "identity", "registration"];
  if (answers.registration.twitch || answers.registration.youtube) {
    steps.push("chat");
  }
  steps.push("normalization", "draws", "extras", "review");
  return steps;
}

interface ProjectCreationWizardProps {
  onCancel(): void;
  onProjectCreated(projectId: string): void;
}

// The real assistant (docs/ux-corrective-roadmap.md UX-R3), replacing
// ProjectHub's earlier honest placeholder note. Progressive disclosure is
// structural, not cosmetic: wizardVisibleSteps recomputes which steps
// exist from the answers so far -- e.g. the "chat" step (join command
// convention) only exists at all when Twitch or YouTube registration is
// selected, it isn't just hidden/disabled.
export function ProjectCreationWizard({ onCancel, onProjectCreated }: ProjectCreationWizardProps) {
  const [answers, setAnswers] = useState<WizardAnswers>(defaultWizardAnswers);
  const [currentStepId, setCurrentStepId] = useState<WizardStepId>("usage");
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<string | null>(null);

  const visibleSteps = wizardVisibleSteps(answers);
  const currentIndex = Math.max(0, visibleSteps.indexOf(currentStepId));
  const activeStepId = visibleSteps[currentIndex] ?? "usage";

  function applyPreset(preset: WizardPreset) {
    setAnswers((current) => ({ ...current, ...preset.answers, presetId: preset.id }));
  }

  function goNext() {
    const nextIndex = Math.min(currentIndex + 1, visibleSteps.length - 1);
    setCurrentStepId(visibleSteps[nextIndex]);
  }

  function goBack() {
    const previousIndex = Math.max(currentIndex - 1, 0);
    setCurrentStepId(visibleSteps[previousIndex]);
  }

  async function handleCreate() {
    setCreating(true);
    setCreateError(null);

    try {
      const created = await createProject(answers.projectName, answers.seasonName);
      if (!created) {
        setCreateError("Indisponible en prévisualisation web.");
        return;
      }

      const manifest: ProjectFeatureManifest = {
        schemaVersion: 1,
        configuredAt: null,
        seasons: answers.seasons,
        publicLeaderboard: answers.publicLeaderboard,
        registration: answers.registration,
        queue: answers.queue,
        draw: answers.draw,
        allowDrawSystemSwitch: answers.allowDrawSystemSwitch,
        secondaryDraws: answers.secondaryDraws,
        chainedDraws: answers.chainedDraws,
        dice: answers.dice,
        obs: answers.obs,
        chatAutomation: answers.chatAutomation,
        externalAutomation: answers.externalAutomation,
        synchronization: answers.synchronization
      };
      await updateProjectFeatureManifest(created.projectId, manifest);

      const ignoredSeparators = answers.ignoredSeparatorsText
        .split(",")
        .map((separator) => separator.trim())
        .filter((separator) => separator.length > 0);
      await updateProjectNormalizationSettings(created.projectId, {
        caseSensitive: answers.caseSensitive,
        trimWhitespace: answers.trimWhitespace,
        unicode: answers.unicode,
        ignoredSeparators
      });

      onProjectCreated(created.projectId);
    } catch (error) {
      setCreateError(error instanceof Error ? error.message : String(error));
    } finally {
      setCreating(false);
    }
  }

  return (
    <div className="project-hub">
      <div className="project-hub-card wizard-card">
        <div className="project-hub-brand">
          <div className="project-hub-brand-mark" aria-hidden="true">
            PP
          </div>
          <h1>Créer un projet</h1>
        </div>

        <ol className="wizard-steps" aria-label="Étapes">
          {visibleSteps.map((stepId, index) => (
            <li key={stepId} className={index === currentIndex ? "wizard-step-current" : ""}>
              {wizardStepLabel(stepId)}
            </li>
          ))}
        </ol>

        <section
          className="project-hub-section"
          aria-label={`Étape : ${wizardStepLabel(activeStepId)}`}
        >
          {activeStepId === "usage" ? (
            <WizardUsageStep answers={answers} onSelectPreset={applyPreset} />
          ) : null}
          {activeStepId === "identity" ? (
            <WizardIdentityStep
              answers={answers}
              onChange={(patch) => setAnswers((current) => ({ ...current, ...patch }))}
            />
          ) : null}
          {activeStepId === "registration" ? (
            <WizardRegistrationStep
              registration={answers.registration}
              onChange={(registration) => setAnswers((current) => ({ ...current, registration }))}
            />
          ) : null}
          {activeStepId === "chat" ? <WizardChatStep /> : null}
          {activeStepId === "normalization" ? (
            <WizardNormalizationStep
              answers={answers}
              onChange={(patch) => setAnswers((current) => ({ ...current, ...patch }))}
            />
          ) : null}
          {activeStepId === "draws" ? (
            <WizardDrawsStep
              answers={answers}
              onChange={(patch) => setAnswers((current) => ({ ...current, ...patch }))}
            />
          ) : null}
          {activeStepId === "extras" ? (
            <WizardExtrasStep
              answers={answers}
              onChange={(patch) => setAnswers((current) => ({ ...current, ...patch }))}
            />
          ) : null}
          {activeStepId === "review" ? <WizardReviewStep answers={answers} /> : null}
        </section>

        {createError ? <small className="credential-test-error">{createError}</small> : null}

        <div className="wizard-nav">
          <button type="button" className="compact-command" onClick={onCancel}>
            Annuler
          </button>
          <div className="wizard-nav-primary">
            {currentIndex > 0 ? (
              <button type="button" className="compact-command" onClick={goBack}>
                Précédent
              </button>
            ) : null}
            {activeStepId === "review" ? (
              <button
                type="button"
                className="compact-command primary-soft"
                disabled={creating || answers.projectName.trim().length === 0}
                onClick={() => void handleCreate()}
              >
                {creating ? "Création…" : "Créer le projet"}
              </button>
            ) : (
              <button
                type="button"
                className="compact-command primary-soft"
                disabled={activeStepId === "identity" && answers.projectName.trim().length === 0}
                onClick={goNext}
              >
                Suivant
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

function wizardStepLabel(stepId: WizardStepId): string {
  switch (stepId) {
    case "usage":
      return "Usage";
    case "identity":
      return "Nom du projet";
    case "registration":
      return "Inscriptions";
    case "chat":
      return "Commandes chat";
    case "normalization":
      return "Normalisation des pseudos";
    case "draws":
      return "Systèmes de tirage";
    case "extras":
      return "Fonctionnalités additionnelles";
    case "review":
      return "Résumé";
    default:
      return stepId;
  }
}

function WizardUsageStep({
  answers,
  onSelectPreset
}: {
  answers: WizardAnswers;
  onSelectPreset(preset: WizardPreset): void;
}) {
  return (
    <div className="wizard-preset-list">
      <p className="credentials-note">Que voulez-vous organiser ?</p>
      {wizardPresets.map((preset) => (
        <label
          key={preset.id}
          className={
            answers.presetId === preset.id ? "wizard-preset-row wizard-preset-selected" : "wizard-preset-row"
          }
        >
          <input
            type="radio"
            name="wizard-preset"
            checked={answers.presetId === preset.id}
            onChange={() => onSelectPreset(preset)}
          />
          <span>
            <strong>{preset.label}</strong>
            <small>{preset.description}</small>
          </span>
        </label>
      ))}
    </div>
  );
}

function WizardIdentityStep({
  answers,
  onChange
}: {
  answers: WizardAnswers;
  onChange(patch: Partial<WizardAnswers>): void;
}) {
  return (
    <div className="credential-field">
      <label htmlFor="wizard-project-name">Nom du projet</label>
      <input
        id="wizard-project-name"
        type="text"
        value={answers.projectName}
        autoComplete="off"
        onChange={(event) => onChange({ projectName: event.target.value })}
      />
      <label htmlFor="wizard-season-name">Nom de la première saison</label>
      <input
        id="wizard-season-name"
        type="text"
        value={answers.seasonName}
        autoComplete="off"
        onChange={(event) => onChange({ seasonName: event.target.value })}
      />
    </div>
  );
}

function WizardRegistrationStep({
  registration,
  onChange
}: {
  registration: RegistrationFeatures;
  onChange(value: RegistrationFeatures): void;
}) {
  const options: { key: keyof RegistrationFeatures; label: string }[] = [
    { key: "manual", label: "Manuellement par l'organisation" },
    { key: "csv", label: "Import CSV" },
    { key: "twitch", label: "Twitch" },
    { key: "youtube", label: "YouTube" }
  ];

  return (
    <div>
      <p className="credentials-note">Comment les participants peuvent-ils s&apos;inscrire ?</p>
      <div className="source-grid" aria-label="Sources d'inscription">
        {options.map((option) => (
          <label key={option.key} className="toggle-row">
            <input
              type="checkbox"
              checked={registration[option.key]}
              onChange={(event) =>
                onChange({ ...registration, [option.key]: event.target.checked })
              }
            />
            {option.label}
          </label>
        ))}
      </div>
    </div>
  );
}

function WizardChatStep() {
  return (
    <div className="credentials-note">
      <p>
        Les viewers s&apos;inscrivent avec <code>!inscription [PseudoInGame]</code>. Exécuter la
        commande vaut acceptation des règles/modalités annoncées par l&apos;organisation — aucun
        formulaire supplémentaire n&apos;est requis pour ce cas d&apos;usage.
      </p>
      <p>
        Rejoindre/quitter la file d&apos;attente utilise <code>!join</code> et <code>!leave</code>.
      </p>
    </div>
  );
}

function WizardNormalizationStep({
  answers,
  onChange
}: {
  answers: WizardAnswers;
  onChange(patch: Partial<WizardAnswers>): void;
}) {
  return (
    <div className="normalization-box">
      <label className="toggle-row">
        <input
          type="checkbox"
          checked={!answers.caseSensitive}
          onChange={(event) => onChange({ caseSensitive: !event.target.checked })}
        />
        <code>DragonYGO</code> et <code>dragonygo</code> doivent-ils être considérés comme le même
        pseudo ?
      </label>
      <label className="toggle-row">
        <input
          type="checkbox"
          checked={answers.trimWhitespace}
          onChange={(event) => onChange({ trimWhitespace: event.target.checked })}
        />
        Les espaces au début et à la fin doivent-ils être ignorés ?
      </label>
      <button
        type="button"
        className="compact-command"
        aria-expanded={answers.showAdvancedNormalization}
        onClick={() =>
          onChange({ showAdvancedNormalization: !answers.showAdvancedNormalization })
        }
      >
        Options avancées
      </button>
      {answers.showAdvancedNormalization ? (
        <div className="credential-field">
          <label htmlFor="wizard-unicode">Normalisation Unicode</label>
          <select
            id="wizard-unicode"
            value={answers.unicode}
            onChange={(event) =>
              onChange({
                unicode: event.target.value as GameNameNormalizationSettings["unicode"]
              })
            }
          >
            {(["NFKC", "NFC", "NFD", "NFKD", "none"] as GameNameNormalizationSettings["unicode"][]).map(
              (value) => (
                <option key={value} value={value}>
                  {value}
                </option>
              )
            )}
          </select>
          <label htmlFor="wizard-separators">Séparateurs ignorés (séparés par des virgules)</label>
          <input
            id="wizard-separators"
            type="text"
            placeholder="-, _, ."
            value={answers.ignoredSeparatorsText}
            onChange={(event) => onChange({ ignoredSeparatorsText: event.target.value })}
          />
        </div>
      ) : null}
      <p className="credentials-note">
        Ces réglages resteront modifiables plus tard depuis Projet → Participants → Règles
        d&apos;identité.
      </p>
    </div>
  );
}

function WizardDrawsStep({
  answers,
  onChange
}: {
  answers: WizardAnswers;
  onChange(patch: Partial<WizardAnswers>): void;
}) {
  return (
    <div>
      <p className="credentials-note">
        Quels systèmes voulez-vous pouvoir utiliser dans ce projet ? Seuls le tirage pondéré et sa
        variante structurée sont implémentés aujourd&apos;hui — les autres systèmes restent
        sélectionnables pour enregistrer votre intention, mais n&apos;activeront aucune interface
        tant qu&apos;ils ne seront pas construits.
      </p>
      <div className="source-grid" aria-label="Systèmes de tirage">
        {drawSystemOptions.map((option) => {
          const details = drawSystemDetails[option.key];

          return (
            <label key={option.key} className="toggle-row draw-system-option">
              <input
                type="checkbox"
                checked={answers.draw[option.key]}
                onChange={(event) =>
                  onChange({ draw: { ...answers.draw, [option.key]: event.target.checked } })
                }
              />
              {option.label}
              {option.implemented ? null : <small> · Bientôt disponible</small>}
              <span
                className="info-icon"
                tabIndex={0}
                title={`${details.description} ${details.example}`}
              >
                <Info size={14} aria-hidden="true" />
                <span className="info-tooltip" role="tooltip" aria-hidden="true">
                  <strong>{details.description}</strong>
                  <span>{details.example}</span>
                </span>
              </span>
            </label>
          );
        })}
      </div>
      <label className="toggle-row">
        <input
          type="checkbox"
          checked={answers.allowDrawSystemSwitch}
          onChange={(event) => onChange({ allowDrawSystemSwitch: event.target.checked })}
        />
        Permettre de changer de système en cours de projet
      </label>
    </div>
  );
}

function WizardExtrasStep({
  answers,
  onChange
}: {
  answers: WizardAnswers;
  onChange(patch: Partial<WizardAnswers>): void;
}) {
  const chatDependent = answers.registration.twitch || answers.registration.youtube;

  return (
    <div className="source-grid" aria-label="Fonctionnalités additionnelles">
      <label className="toggle-row">
        <input
          type="checkbox"
          checked={answers.secondaryDraws}
          onChange={(event) => onChange({ secondaryDraws: event.target.checked })}
        />
        Tirages secondaires (règle de partie indépendante du pool de joueurs)
      </label>
      {answers.secondaryDraws ? (
        <label className="toggle-row">
          <input
            type="checkbox"
            checked={answers.chainedDraws}
            onChange={(event) => onChange({ chainedDraws: event.target.checked })}
          />
          Chaînage (tirage joueurs → tirage règle → dés → automatisation)
        </label>
      ) : null}
      <label className="toggle-row">
        <input
          type="checkbox"
          checked={answers.dice}
          onChange={(event) => onChange({ dice: event.target.checked })}
        />
        Dés
      </label>
      <label className="toggle-row">
        <input
          type="checkbox"
          checked={answers.obs}
          onChange={(event) => onChange({ obs: event.target.checked })}
        />
        OBS
      </label>
      {chatDependent ? (
        <label className="toggle-row">
          <input
            type="checkbox"
            checked={answers.chatAutomation}
            onChange={(event) => onChange({ chatAutomation: event.target.checked })}
          />
          Automatisation de chat
        </label>
      ) : null}
      {chatDependent ? (
        <label className="toggle-row">
          <input
            type="checkbox"
            checked={answers.externalAutomation.streamerBot}
            onChange={(event) =>
              onChange({
                externalAutomation: {
                  ...answers.externalAutomation,
                  streamerBot: event.target.checked
                }
              })
            }
          />
          Streamer.bot
        </label>
      ) : null}
      {chatDependent ? (
        <label className="toggle-row">
          <input
            type="checkbox"
            checked={answers.externalAutomation.mixItUp}
            onChange={(event) =>
              onChange({
                externalAutomation: {
                  ...answers.externalAutomation,
                  mixItUp: event.target.checked
                }
              })
            }
          />
          Mix It Up
        </label>
      ) : null}
      <label className="toggle-row">
        <input
          type="checkbox"
          checked={answers.synchronization}
          onChange={(event) => onChange({ synchronization: event.target.checked })}
        />
        Synchronisation multi-organisateurs
      </label>
      <label className="toggle-row">
        <input
          type="checkbox"
          checked={answers.publicLeaderboard}
          onChange={(event) => onChange({ publicLeaderboard: event.target.checked })}
        />
        Classement public
      </label>
      <label className="toggle-row">
        <input
          type="checkbox"
          checked={answers.seasons}
          onChange={(event) => onChange({ seasons: event.target.checked })}
        />
        Saisons multiples
      </label>
      <label className="toggle-row">
        <input
          type="checkbox"
          checked={answers.queue}
          onChange={(event) => onChange({ queue: event.target.checked })}
        />
        File d&apos;attente
      </label>
    </div>
  );
}

function WizardReviewStep({ answers }: { answers: WizardAnswers }) {
  const enabledRegistration = (Object.keys(answers.registration) as (keyof RegistrationFeatures)[])
    .filter((key) => answers.registration[key])
    .join(", ");
  const enabledDraws = drawSystemOptions
    .filter((option) => answers.draw[option.key])
    .map((option) => option.label)
    .join(", ");

  return (
    <div className="summary-line">
      <p>
        <strong>{answers.projectName || "(sans nom)"}</strong> · saison «{" "}
        {answers.seasonName || "Saison 1"} »
      </p>
      <p>Inscriptions : {enabledRegistration || "aucune"}</p>
      <p>Systèmes de tirage : {enabledDraws || "aucun"}</p>
      <p>
        Dés : {answers.dice ? "oui" : "non"} · OBS : {answers.obs ? "oui" : "non"} ·
        Synchronisation : {answers.synchronization ? "oui" : "non"} · Classement public :{" "}
        {answers.publicLeaderboard ? "oui" : "non"}
      </p>
    </div>
  );
}

type FeatureManifestBooleanKey =
  | "seasons"
  | "publicLeaderboard"
  | "queue"
  | "dice"
  | "obs"
  | "chatAutomation"
  | "synchronization"
  | "allowDrawSystemSwitch"
  | "secondaryDraws"
  | "chainedDraws";

const featureManifestToggles: { key: FeatureManifestBooleanKey; label: string }[] = [
  { key: "seasons", label: "Saisons" },
  { key: "publicLeaderboard", label: "Classement public" },
  { key: "queue", label: "File de participation" },
  { key: "dice", label: "Dés" },
  { key: "obs", label: "OBS" },
  { key: "chatAutomation", label: "Automatisation chat" },
  { key: "synchronization", label: "Synchronisation" },
  { key: "allowDrawSystemSwitch", label: "Changement de système de tirage" },
  { key: "secondaryDraws", label: "Tirages secondaires" },
  { key: "chainedDraws", label: "Tirages enchaînés" }
];

interface FeatureManifestPanelProps {
  manifest: ProjectFeatureManifest | null;
  hasActiveProject: boolean;
  mutation: string | null;
  onSave(manifest: ProjectFeatureManifest): void;
}

// UX-R15: the review/adjust surface for the Feature Manifest -- both for a
// project the migration effect just auto-configured (App.tsx's
// deduceInitialFeatureManifest effect) and for fine-tuning what the
// creation wizard set. Draw-type-level toggles are deliberately not
// exposed here: only `weighted`/`weightedStructured` have a real engine
// behind them (src/domain/drawEngine.ts), so a dozen more checkboxes for
// unbuilt draw types would invite configuring something that can't
// actually run -- see docs/ux-corrective-roadmap.md UX-R15.
function FeatureManifestPanel({ manifest, hasActiveProject, mutation, onSave }: FeatureManifestPanelProps) {
  const [draft, setDraft] = useState<ProjectFeatureManifest | null>(manifest);

  useEffect(() => {
    setDraft(manifest);
  }, [manifest]);

  if (!hasActiveProject) {
    return (
      <article className="panel feature-manifest-panel" id="feature-manifest">
        <div className="panel-heading">
          <div>
            <p className="eyebrow">Configuration</p>
            <h2>Fonctionnalités du projet</h2>
          </div>
          <Wrench size={22} aria-hidden="true" />
        </div>
        <p className="empty-note">Aucun projet actif.</p>
      </article>
    );
  }

  const effective = draft ?? defaultFeatureManifest;

  function updateField(key: FeatureManifestBooleanKey, value: boolean) {
    setDraft({ ...effective, [key]: value });
  }

  function updateRegistration(key: keyof RegistrationFeatures, value: boolean) {
    setDraft({ ...effective, registration: { ...effective.registration, [key]: value } });
  }

  function updateExternalAutomation(key: keyof ExternalAutomationFeatures, value: boolean) {
    setDraft({
      ...effective,
      externalAutomation: { ...effective.externalAutomation, [key]: value }
    });
  }

  return (
    <article className="panel feature-manifest-panel" id="feature-manifest">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Configuration</p>
          <h2>Fonctionnalités du projet</h2>
        </div>
        <Wrench size={22} aria-hidden="true" />
      </div>

      <p className="credentials-note">
        {effective.configuredAt
          ? `Configuré le ${new Date(effective.configuredAt).toLocaleString()}`
          : "Pas encore configuré -- une configuration par défaut est utilisée."}{" "}
        Désactiver une fonctionnalité cache son UI, elle ne touche jamais aux données déjà
        enregistrées.
      </p>

      <div className="feature-manifest-toggles">
        {featureManifestToggles.map((toggle) => (
          <label key={toggle.key} className="toggle-row compact">
            <input
              type="checkbox"
              checked={effective[toggle.key]}
              onChange={(event) => updateField(toggle.key, event.target.checked)}
            />
            {toggle.label}
          </label>
        ))}
      </div>

      <p className="eyebrow">Inscription</p>
      <div className="feature-manifest-toggles">
        {(Object.keys(effective.registration) as (keyof RegistrationFeatures)[]).map((key) => (
          <label key={key} className="toggle-row compact">
            <input
              type="checkbox"
              checked={effective.registration[key]}
              onChange={(event) => updateRegistration(key, event.target.checked)}
            />
            {registrationFeatureLabels[key]}
          </label>
        ))}
      </div>

      <p className="eyebrow">Automatisation externe</p>
      <div className="feature-manifest-toggles">
        {(Object.keys(effective.externalAutomation) as (keyof ExternalAutomationFeatures)[]).map(
          (key) => (
            <label key={key} className="toggle-row compact">
              <input
                type="checkbox"
                checked={effective.externalAutomation[key]}
                onChange={(event) => updateExternalAutomation(key, event.target.checked)}
              />
              {externalAutomationFeatureLabels[key]}
            </label>
          )
        )}
      </div>

      <button
        type="button"
        className="compact-command primary-soft"
        onClick={() => onSave(effective)}
        title="Sauvegarder la configuration"
        aria-label="Sauvegarder la configuration"
      >
        <Save size={16} />
        Sauvegarder
      </button>

      {mutation ? <div className="automation-note">{mutation}</div> : null}
    </article>
  );
}

interface SetupAssistantProps {
  setupType: SetupType;
  sources: Set<SourceKey>;
  persistenceHealth: PersistenceHealth;
  seedSummary: SeedSummary | null;
  localProjects: ProjectSummary[];
  localExports: LocalExportSummary[];
  exportSummary: ExportSummary | null;
  importSummary: ImportSummary | null;
  projectReadinessReport: ProjectReadinessReport;
  leaderboard: LeaderboardRow[];
  onSetupTypeChange(value: SetupType): void;
  onToggleSource(value: SourceKey): void;
  onSeedLocalProject(): void;
  onExportLocalProject(projectId: string): void;
  onImportLocalExport(fileName: string): void;
  onProjectCreatedFromTemplate(projectId: string): void;
}

function SetupAssistant({
  setupType,
  sources,
  persistenceHealth,
  seedSummary,
  localProjects,
  localExports,
  exportSummary,
  importSummary,
  projectReadinessReport,
  leaderboard,
  onSetupTypeChange,
  onToggleSource,
  onSeedLocalProject,
  onExportLocalProject,
  onImportLocalExport,
  onProjectCreatedFromTemplate
}: SetupAssistantProps) {
  const activeProject = localProjects[0];

  return (
    <article className="panel setup-panel" id="settings">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Assistant</p>
          <h2>Configuration active</h2>
        </div>
        <ClipboardList size={22} aria-hidden="true" />
      </div>

      <div className="segmented-control" aria-label="Type de projet">
        {Object.entries(setupLabels).map(([value, label]) => (
          <button
            key={value}
            type="button"
            className={setupType === value ? "selected" : ""}
            onClick={() => onSetupTypeChange(value as SetupType)}
          >
            {label}
          </button>
        ))}
      </div>

      <div className="source-grid" aria-label="Sources d'inscription">
        {(Object.keys(sourceLabels) as SourceKey[]).map((source) => (
          <label key={source} className="toggle-row">
            <input
              type="checkbox"
              checked={sources.has(source)}
              onChange={() => onToggleSource(source)}
            />
            <span>{sourceLabels[source]}</span>
          </label>
        ))}
      </div>

      <div className="summary-line">
        <Link2 size={18} aria-hidden="true" />
        <span>
          {setupLabels[setupType]} · {Array.from(sources).map((source) => sourceLabels[source]).join(", ")}
        </span>
      </div>

      <div className={`project-readiness ${projectReadinessReport.status}`}>
        <div>
          <span className="metric-label">Pré-live</span>
          <strong>{projectReadinessStatusLabels[projectReadinessReport.status]}</strong>
        </div>
        <span>
          {projectReadinessReport.readyCount}/{projectReadinessReport.checks.length} OK
        </span>
      </div>

      <ul className="project-readiness-list" aria-label="Checklist pré-live du projet">
        {projectReadinessReport.checks.map((check) => (
          <li key={check.key}>
            <div className="project-readiness-main">
              <strong>{check.label}</strong>
              <small>{check.message}</small>
            </div>
            <span className={`project-readiness-status ${check.status}`}>
              {projectReadinessCheckStatusLabels[check.status]}
            </span>
          </li>
        ))}
      </ul>

      <div className="persistence-row">
        <Database size={20} aria-hidden="true" />
        <div>
          <span className="metric-label">SQLite</span>
          <strong>
            {persistenceHealth.mode === "web-preview"
              ? "Prévisualisation web"
              : `${persistenceHealth.projectCount} projet · ${persistenceHealth.eventCount} événements`}
          </strong>
          {seedSummary ? (
            <small>
              {seedSummary.participantCount} participants · {seedSummary.eventCount} événements
            </small>
          ) : null}
        </div>
        <button
          type="button"
          className="compact-command"
          onClick={onSeedLocalProject}
          disabled={persistenceHealth.mode !== "tauri-sqlite"}
        >
          Seed
        </button>
      </div>

      <div className="local-project-list" aria-label="Projets locaux">
        {localProjects.length === 0 ? (
          <div className="empty-local-project">
            <span>Aucun projet SQLite local</span>
          </div>
        ) : (
          localProjects.map((project) => (
            <div className="local-project-row" key={project.id}>
              <div>
                <strong>{project.name}</strong>
                <small>
                  {project.seasonCount} saison · {project.participantCount} participants ·{" "}
                  {project.eventCount} événements
                </small>
              </div>
              <button
                type="button"
                className="compact-command"
                onClick={() => onExportLocalProject(project.id)}
                title="Exporter le projet"
                aria-label={`Exporter ${project.name}`}
              >
                <Download size={16} />
              </button>
            </div>
          ))
        )}
      </div>

      {exportSummary ? (
        <div className="export-note">
          <Download size={16} aria-hidden="true" />
          <span>
            Export {exportSummary.projectName} · {Math.ceil(exportSummary.bytes / 1024)} Ko
          </span>
        </div>
      ) : null}

      <div className="local-export-list" aria-label="Exports locaux">
        {localExports.length === 0 ? (
          <div className="empty-local-project">
            <span>Aucun export local</span>
          </div>
        ) : (
          localExports.slice(0, 3).map((exportFile) => (
            <div className="local-project-row" key={exportFile.fileName}>
              <div>
                <strong>{exportFile.fileName}</strong>
                <small>{Math.ceil(exportFile.bytes / 1024)} Ko</small>
              </div>
              <button
                type="button"
                className="compact-command"
                onClick={() => onImportLocalExport(exportFile.fileName)}
                title="Importer cet export"
                aria-label={`Importer ${exportFile.fileName}`}
              >
                <Upload size={16} />
              </button>
            </div>
          ))
        )}
      </div>

      {importSummary ? (
        <div className="export-note">
          <Upload size={16} aria-hidden="true" />
          <span>
            {importSummary.status === "imported" ? "Import" : "Déjà présent"}{" "}
            {importSummary.projectName}
          </span>
        </div>
      ) : null}

      <InstallationSettingsPanel />
      <IntegrationCredentialsPanel />
      <AssetLibraryPanel />
      <SyncPanel projectId={activeProject?.id ?? null} />
      <SyncConflictsPanel projectId={activeProject?.id ?? null} />
      <SyncPresencePanel projectId={activeProject?.id ?? null} />
      <PublicViewPanel
        leaderboard={leaderboard}
        projectName={activeProject?.name ?? "PoolAuPot"}
        projectId={activeProject?.id ?? null}
      />
      <SeasonsPanel projectId={activeProject?.id ?? null} />
      <DuelRuleCatalogPanel projectId={activeProject?.id ?? null} />
      <TemplatesPanel
        projectId={activeProject?.id ?? null}
        projectName={activeProject?.name ?? "PoolAuPot"}
        onProjectCreated={onProjectCreatedFromTemplate}
      />
    </article>
  );
}

interface CredentialFieldSpec {
  key: string;
  label: string;
  placeholder?: string;
  secret: boolean;
}

interface IntegrationCredentialGroup {
  namespace: SecretNamespace;
  label: string;
  fields: CredentialFieldSpec[];
}

const integrationCredentialGroups: IntegrationCredentialGroup[] = [
  {
    namespace: "twitch",
    label: "Twitch",
    fields: [
      { key: "clientId", label: "Client ID", secret: false },
      { key: "clientSecret", label: "Client secret", secret: true },
      { key: "redirectUri", label: "Redirect URI", placeholder: "http://localhost:PORT/callback", secret: false }
    ]
  },
  {
    namespace: "youtube",
    label: "YouTube",
    fields: [
      { key: "clientId", label: "Client ID", secret: false },
      { key: "clientSecret", label: "Client secret", secret: true }
    ]
  },
  {
    namespace: "obs",
    label: "OBS WebSocket",
    fields: [
      { key: "host", label: "Hôte", placeholder: "127.0.0.1", secret: false },
      { key: "port", label: "Port", placeholder: "4455", secret: false },
      { key: "password", label: "Mot de passe", secret: true }
    ]
  }
];

interface CredentialFieldState {
  draft: string;
  configured: boolean;
  saving: boolean;
}

function credentialFieldStateKey(namespace: SecretNamespace, fieldKey: string): string {
  return `${namespace}:${fieldKey}`;
}

type ObsTestState =
  | { status: "idle" }
  | { status: "testing" }
  | { status: "success"; summary: ObsConnectionSummary }
  | { status: "error"; message: string };

export function IntegrationCredentialsPanel() {
  const [fieldStates, setFieldStates] = useState<Record<string, CredentialFieldState>>({});
  const [loaded, setLoaded] = useState(!isTauriRuntime());
  const [obsTestState, setObsTestState] = useState<ObsTestState>({ status: "idle" });

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }

    let cancelled = false;

    async function loadConfiguredState() {
      const next: Record<string, CredentialFieldState> = {};

      for (const group of integrationCredentialGroups) {
        for (const field of group.fields) {
          const existing = await readIntegrationSecret(group.namespace, field.key);
          next[credentialFieldStateKey(group.namespace, field.key)] = {
            draft: "",
            configured: existing !== null,
            saving: false
          };
        }
      }

      if (!cancelled) {
        setFieldStates(next);
        setLoaded(true);
      }
    }

    void loadConfiguredState();

    return () => {
      cancelled = true;
    };
  }, []);

  function updateDraft(namespace: SecretNamespace, fieldKey: string, draft: string) {
    const stateKey = credentialFieldStateKey(namespace, fieldKey);
    setFieldStates((current) => ({
      ...current,
      [stateKey]: { ...(current[stateKey] ?? { draft: "", configured: false, saving: false }), draft }
    }));
  }

  async function handleSave(namespace: SecretNamespace, fieldKey: string) {
    const stateKey = credentialFieldStateKey(namespace, fieldKey);
    const field = fieldStates[stateKey];

    if (!field || field.draft.trim().length === 0) {
      return;
    }

    setFieldStates((current) => ({ ...current, [stateKey]: { ...current[stateKey], saving: true } }));
    await storeIntegrationSecret(namespace, fieldKey, field.draft.trim());
    setFieldStates((current) => ({
      ...current,
      [stateKey]: { draft: "", configured: true, saving: false }
    }));
  }

  async function handleClear(namespace: SecretNamespace, fieldKey: string) {
    const stateKey = credentialFieldStateKey(namespace, fieldKey);
    setFieldStates((current) => ({ ...current, [stateKey]: { ...current[stateKey], saving: true } }));
    await deleteIntegrationSecret(namespace, fieldKey);
    setFieldStates((current) => ({
      ...current,
      [stateKey]: { draft: "", configured: false, saving: false }
    }));
  }

  async function handleTestObsConnection() {
    setObsTestState({ status: "testing" });

    try {
      const summary = await checkObsConnection();
      if (summary) {
        setObsTestState({ status: "success", summary });
      } else {
        setObsTestState({
          status: "error",
          message: "Indisponible en prévisualisation web."
        });
      }
    } catch (error) {
      setObsTestState({
        status: "error",
        message: error instanceof Error ? error.message : String(error)
      });
    }
  }

  return (
    <div className="integration-credentials" aria-label="Identifiants d'intégrations">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Intégrations</p>
          <h3>Identifiants locaux</h3>
        </div>
        <KeyRound size={20} aria-hidden="true" />
      </div>
      <p className="credentials-note">
        Ces identifiants restent sur cette installation, dans le trousseau du système
        d&apos;exploitation (Windows Credential Manager, Keychain ou Secret Service). Ils ne sont
        jamais écrits dans le projet, les exports ni les journaux, et ne sont jamais fournis avec
        le code de l&apos;application.
      </p>

      {!isTauriRuntime() ? (
        <p className="credentials-note">
          Indisponible en prévisualisation web — ouvrez l&apos;application de bureau pour saisir des
          identifiants.
        </p>
      ) : null}

      {isTauriRuntime() && loaded
        ? integrationCredentialGroups.map((group) => (
            <div className="credentials-group" key={group.namespace}>
              <strong>{group.label}</strong>
              {group.fields.map((field) => {
                const stateKey = credentialFieldStateKey(group.namespace, field.key);
                const fieldState = fieldStates[stateKey] ?? {
                  draft: "",
                  configured: false,
                  saving: false
                };

                return (
                  <div className="credential-field" key={stateKey}>
                    <label htmlFor={`credential-${stateKey}`}>{field.label}</label>
                    {fieldState.configured ? (
                      <div className="credential-configured-row">
                        <span className="credential-configured-badge">Configuré</span>
                        <button
                          type="button"
                          className="compact-command"
                          disabled={fieldState.saving}
                          onClick={() => void handleClear(group.namespace, field.key)}
                          aria-label={`Supprimer ${group.label} ${field.label}`}
                        >
                          Supprimer
                        </button>
                      </div>
                    ) : (
                      <div className="credential-input-row">
                        <input
                          id={`credential-${stateKey}`}
                          type={field.secret ? "password" : "text"}
                          placeholder={field.placeholder}
                          value={fieldState.draft}
                          autoComplete="off"
                          onChange={(event) => updateDraft(group.namespace, field.key, event.target.value)}
                        />
                        <button
                          type="button"
                          className="compact-command"
                          disabled={fieldState.saving || fieldState.draft.trim().length === 0}
                          onClick={() => void handleSave(group.namespace, field.key)}
                          aria-label={`Enregistrer ${group.label} ${field.label}`}
                        >
                          Enregistrer
                        </button>
                      </div>
                    )}
                  </div>
                );
              })}
              {group.namespace === "obs" ? (
                <div className="credential-test-row">
                  <button
                    type="button"
                    className="compact-command"
                    disabled={obsTestState.status === "testing"}
                    onClick={() => void handleTestObsConnection()}
                  >
                    Tester la connexion
                  </button>
                  {obsTestState.status === "testing" ? <small>Connexion en cours…</small> : null}
                  {obsTestState.status === "success" ? (
                    <small className="credential-test-success">
                      Connecté · OBS {obsTestState.summary.obsStudioVersion ?? "?"} · WebSocket{" "}
                      {obsTestState.summary.obsWebSocketVersion ?? "?"}
                      {obsTestState.summary.authenticated ? " · authentifié" : ""}
                    </small>
                  ) : null}
                  {obsTestState.status === "error" ? (
                    <small className="credential-test-error">{obsTestState.message}</small>
                  ) : null}
                </div>
              ) : null}
            </div>
          ))
        : null}
    </div>
  );
}

const ASSET_LIBRARY_PROJECT_ID = "project_poolaupot";

const assetLibrarySlots: { id: AssetLibrarySlotId; label: string }[] = [
  { id: "queue.waiting", label: "File d'attente en attente" },
  { id: "draw.result", label: "Résultat de tirage" },
  { id: "leaderboard.win", label: "Victoire (leaderboard)" },
  { id: "leaderboard.loss", label: "Défaite (leaderboard)" },
  { id: "chat.join", label: "Chat — arrivée" },
  { id: "chat.leave", label: "Chat — départ" },
  { id: "automation.placeholder", label: "Automation — média par défaut" }
];

const assetFileDialogFilters = [{ name: "Images", extensions: ["png", "gif", "webp"] }];

function parentDirectory(filePath: string): string {
  const lastSeparator = Math.max(filePath.lastIndexOf("/"), filePath.lastIndexOf("\\"));
  return lastSeparator === -1 ? filePath : filePath.slice(0, lastSeparator);
}

/**
 * Renders the organizer's configured local asset for a slot, if any is
 * linked (see AssetLibraryPanel). Renders nothing when unconfigured or
 * outside the Tauri runtime, so every call site stays safe to render
 * unconditionally.
 */
export function AssetSlotImage({
  slotId,
  alt,
  className
}: {
  slotId: AssetLibrarySlotId;
  alt: string;
  className?: string;
}) {
  const [filePath, setFilePath] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }

    let cancelled = false;

    async function loadLink() {
      const summary = await getProjectAssetLinks(ASSET_LIBRARY_PROJECT_ID);
      const link = summary?.links.find((item) => item.slotId === slotId);
      if (!link) {
        return;
      }

      await allowAssetFolder(parentDirectory(link.filePath));
      if (!cancelled) {
        setFilePath(link.filePath);
      }
    }

    void loadLink();

    return () => {
      cancelled = true;
    };
  }, [slotId]);

  if (!filePath) {
    return null;
  }

  return <img className={className} src={convertFileSrc(filePath)} alt={alt} />;
}

export function AssetLibraryPanel() {
  const [links, setLinks] = useState<Partial<Record<AssetLibrarySlotId, string>>>({});
  const [loaded, setLoaded] = useState(!isTauriRuntime());
  const [saving, setSaving] = useState(false);
  const [saveNote, setSaveNote] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }

    let cancelled = false;

    async function loadExistingLinks() {
      const summary = await getProjectAssetLinks(ASSET_LIBRARY_PROJECT_ID);
      const next: Partial<Record<AssetLibrarySlotId, string>> = {};

      if (summary) {
        const parentDirs = new Set<string>();
        for (const link of summary.links) {
          next[link.slotId] = link.filePath;
          parentDirs.add(parentDirectory(link.filePath));
        }
        for (const dir of parentDirs) {
          await allowAssetFolder(dir);
        }
      }

      if (!cancelled) {
        setLinks(next);
        setLoaded(true);
      }
    }

    void loadExistingLinks();

    return () => {
      cancelled = true;
    };
  }, []);

  async function handleChooseFolder() {
    const folder = await open({ directory: true, multiple: false });
    if (!folder || Array.isArray(folder)) {
      return;
    }

    await allowAssetFolder(folder);
    const matches = await scanLocalAssetFolder(folder);

    setLinks((current) => {
      const next = { ...current };
      for (const match of matches) {
        next[match.slotId] = match.filePath;
      }
      return next;
    });
    setSaveNote(
      matches.length > 0
        ? `${matches.length} correspondance(s) trouvée(s) automatiquement.`
        : "Aucune correspondance automatique — assignez les emplacements manuellement."
    );
  }

  async function handleChooseFileForSlot(slotId: AssetLibrarySlotId) {
    const file = await open({ directory: false, multiple: false, filters: assetFileDialogFilters });
    if (!file || Array.isArray(file)) {
      return;
    }

    await allowAssetFolder(parentDirectory(file));
    setLinks((current) => ({ ...current, [slotId]: file }));
  }

  function handleClearSlot(slotId: AssetLibrarySlotId) {
    setLinks((current) => {
      const next = { ...current };
      delete next[slotId];
      return next;
    });
  }

  async function handleSave() {
    setSaving(true);
    const payload: AssetLinkConfig[] = Object.entries(links).map(([slotId, filePath]) => ({
      slotId: slotId as AssetLibrarySlotId,
      filePath: filePath as string
    }));
    await updateProjectAssetLinks(ASSET_LIBRARY_PROJECT_ID, payload);
    setSaving(false);
    setSaveNote("Bibliothèque d'assets enregistrée.");
  }

  return (
    <div className="integration-credentials" aria-label="Bibliothèque d'assets locaux">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Assets</p>
          <h3>Bibliothèque d&apos;assets locaux</h3>
        </div>
        <ImageIcon size={20} aria-hidden="true" />
      </div>
      <p className="credentials-note">
        Optionnel. Pointez vers un dossier d&apos;emotes/visuels personnels — rien n&apos;est copié
        ni redistribué, seul le chemin local est mémorisé. Formats acceptés : PNG ou WebP
        (statique), GIF (animé), carré recommandé (~112x112 à 256x256), fond transparent
        conseillé, ~2 Mo max par fichier. Les fichiers nommés{" "}
        <code>&lt;emplacement&gt;.png|gif|webp</code> dans le dossier choisi sont assignés
        automatiquement.
      </p>

      {!isTauriRuntime() ? (
        <p className="credentials-note">
          Indisponible en prévisualisation web — ouvrez l&apos;application de bureau pour choisir
          un dossier.
        </p>
      ) : null}

      {isTauriRuntime() && loaded ? (
        <>
          <div className="credential-test-row">
            <button type="button" className="compact-command" onClick={() => void handleChooseFolder()}>
              Choisir un dossier
            </button>
            {saveNote ? <small>{saveNote}</small> : null}
          </div>

          <div className="credentials-group">
            {assetLibrarySlots.map((slot) => {
              const filePath = links[slot.id];
              return (
                <div className="asset-slot-row" key={slot.id}>
                  {filePath ? (
                    <img className="asset-slot-preview" src={convertFileSrc(filePath)} alt="" />
                  ) : (
                    <div className="asset-slot-preview empty" aria-hidden="true" />
                  )}
                  <div className="asset-slot-info">
                    <strong>{slot.label}</strong>
                    <small>{filePath ?? "Non assigné"}</small>
                  </div>
                  <div className="asset-slot-actions">
                    <button
                      type="button"
                      className="compact-command"
                      onClick={() => void handleChooseFileForSlot(slot.id)}
                      aria-label={`Choisir un fichier pour ${slot.label}`}
                    >
                      Choisir
                    </button>
                    {filePath ? (
                      <button
                        type="button"
                        className="compact-command"
                        onClick={() => handleClearSlot(slot.id)}
                        aria-label={`Retirer ${slot.label}`}
                      >
                        Retirer
                      </button>
                    ) : null}
                  </div>
                </div>
              );
            })}
          </div>

          <button
            type="button"
            className="compact-command primary-soft"
            disabled={saving}
            onClick={() => void handleSave()}
          >
            Enregistrer la bibliothèque d&apos;assets
          </button>
        </>
      ) : null}
    </div>
  );
}

type SyncPushState =
  | { status: "idle" }
  | { status: "pushing" }
  | { status: "done"; summary: PushLocalEventsSummary }
  | { status: "error"; message: string };

type SyncPullState =
  | { status: "idle" }
  | { status: "pulling" }
  | { status: "done"; summary: PullRemoteEventsSummary }
  | { status: "error"; message: string };

export function SyncPanel({ projectId }: { projectId: string | null }) {
  const [baseUrlDraft, setBaseUrlDraft] = useState("");
  const [inviteCodeDraft, setInviteCodeDraft] = useState("");
  const [labelDraft, setLabelDraft] = useState("Installation locale");
  const [configured, setConfigured] = useState(false);
  const [loaded, setLoaded] = useState(!isTauriRuntime());
  const [joining, setJoining] = useState(false);
  const [joinError, setJoinError] = useState<string | null>(null);
  const [pushState, setPushState] = useState<SyncPushState>({ status: "idle" });
  const [pullState, setPullState] = useState<SyncPullState>({ status: "idle" });
  const [syncMode, setSyncMode] = useState<SyncMode>("manual");
  const [syncModeError, setSyncModeError] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauriRuntime() || !projectId) {
      return;
    }

    let cancelled = false;

    async function loadConfiguredState() {
      const [baseUrl, mode] = await Promise.all([
        readIntegrationSecret("sync", "baseUrl"),
        getProjectSyncMode(projectId as string)
      ]);
      if (!cancelled) {
        setConfigured(baseUrl !== null);
        if (mode) {
          setSyncMode(mode);
        }
        setLoaded(true);
      }
    }

    void loadConfiguredState();

    return () => {
      cancelled = true;
    };
  }, [projectId]);

  async function handleJoin() {
    if (!projectId) {
      return;
    }

    setJoining(true);
    setJoinError(null);

    try {
      await joinSyncServer(projectId, baseUrlDraft.trim(), inviteCodeDraft.trim(), labelDraft.trim());
      setConfigured(true);
      setBaseUrlDraft("");
      setInviteCodeDraft("");
    } catch (error) {
      setJoinError(error instanceof Error ? error.message : String(error));
    } finally {
      setJoining(false);
    }
  }

  async function handleDisconnect() {
    await deleteIntegrationSecret("sync", "baseUrl");
    await deleteIntegrationSecret("sync", "accessToken");
    setConfigured(false);
    setPushState({ status: "idle" });
  }

  const handlePush = useCallback(async () => {
    if (!projectId) {
      return;
    }

    setPushState({ status: "pushing" });

    try {
      const summary = await pushLocalEvents(projectId);
      if (summary) {
        setPushState({ status: "done", summary });
      } else {
        setPushState({ status: "error", message: "Indisponible en prévisualisation web." });
      }
    } catch (error) {
      setPushState({
        status: "error",
        message: error instanceof Error ? error.message : String(error)
      });
    }
  }, [projectId]);

  const handlePull = useCallback(async () => {
    if (!projectId) {
      return;
    }

    setPullState({ status: "pulling" });

    try {
      const summary = await pullRemoteEvents(projectId);
      if (summary) {
        setPullState({ status: "done", summary });
      } else {
        setPullState({ status: "error", message: "Indisponible en prévisualisation web." });
      }
    } catch (error) {
      setPullState({
        status: "error",
        message: error instanceof Error ? error.message : String(error)
      });
    }
  }, [projectId]);

  async function handleSyncModeChange(nextMode: SyncMode) {
    if (!projectId) {
      return;
    }

    const previousMode = syncMode;
    setSyncMode(nextMode);
    setSyncModeError(null);

    try {
      const result = await updateProjectSyncMode(projectId, nextMode);
      if (result) {
        setSyncMode(result.syncMode);
      } else {
        setSyncMode(previousMode);
        setSyncModeError("Indisponible en prévisualisation web.");
      }
    } catch (error) {
      setSyncMode(previousMode);
      setSyncModeError(error instanceof Error ? error.message : String(error));
    }
  }

  // "automatic"/"realtime" run push then pull on a timer while this panel
  // is mounted (in practice, for as long as a project is open, since the
  // Setup Assistant is never unmounted) -- see getProjectSyncMode's doc
  // comment in localPersistence.ts for what "realtime" actually means
  // here (frequent polling, not server-pushed notifications).
  useEffect(() => {
    if (!isTauriRuntime() || !configured || syncMode === "manual") {
      return;
    }

    const intervalMs = syncMode === "realtime" ? 5_000 : 60_000;
    const intervalId = window.setInterval(() => {
      void (async () => {
        await handlePush();
        await handlePull();
      })();
    }, intervalMs);

    return () => {
      window.clearInterval(intervalId);
    };
  }, [configured, syncMode, handlePush, handlePull]);

  // Layers genuine server-push notification on top of the interval above
  // for "realtime" mode: the sync server signals over SSE the moment
  // another installation's push lands (see wait_for_sync_notification /
  // src-tauri/src/sync.rs), and this pulls immediately rather than
  // waiting for the interval's next tick. The interval stays as-is and
  // keeps acting as a safety-net floor -- it covers the small window
  // where a notification could be missed while this reconnects (each
  // wait resolves once per notification and is called again for the
  // next one, rather than holding one connection open indefinitely) and
  // it's still what drives the push side, since pushing eagerly on every
  // local mutation is a separate, larger feature (see docs/roadmap.md).
  useEffect(() => {
    if (!isTauriRuntime() || !configured || syncMode !== "realtime" || !projectId) {
      return;
    }

    let cancelled = false;

    async function listenForServerNotifications() {
      while (!cancelled) {
        try {
          await waitForSyncNotification(projectId as string);
          if (cancelled) {
            return;
          }
          await handlePull();
        } catch {
          if (cancelled) {
            return;
          }
          await new Promise((resolve) => window.setTimeout(resolve, 3_000));
        }
      }
    }

    void listenForServerNotifications();

    return () => {
      cancelled = true;
    };
  }, [configured, syncMode, handlePull, projectId]);

  return (
    <div className="integration-credentials" aria-label="Synchronisation multi-organisateurs">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Sync</p>
          <h3>Synchronisation multi-organisateurs</h3>
        </div>
        <RefreshCw size={20} aria-hidden="true" />
      </div>
      <p className="credentials-note">
        Optionnel. Connectez ce projet à votre propre serveur de synchronisation auto-hébergé
        (voir <code>sync-server/</code>) pour partager le journal d&apos;événements avec
        d&apos;autres organisateurs. Rien n&apos;est envoyé sans un serveur que vous avez
        configuré vous-même — aucun service tiers n&apos;est impliqué. La plupart des types
        d&apos;événements sont répercutés dans l&apos;affichage après récupération (participants,
        matchs, réglages du classement et de normalisation, files, tirages) ; les règles
        d&apos;automatisation et les liens d&apos;assets restent enregistrés pour l&apos;audit
        sans être reflétés ailleurs, car un chemin de fichier local n&apos;a de sens que sur
        l&apos;installation qui l&apos;a défini.
      </p>

      {!isTauriRuntime() ? (
        <p className="credentials-note">
          Indisponible en prévisualisation web — ouvrez l&apos;application de bureau pour vous
          connecter à un serveur de synchronisation.
        </p>
      ) : null}

      {isTauriRuntime() && !projectId ? (
        <p className="credentials-note">Aucun projet actif.</p>
      ) : null}

      {isTauriRuntime() && projectId && loaded ? (
        configured ? (
          <div className="credential-test-row">
            <span className="credential-configured-badge">Connecté</span>
            <button type="button" className="compact-command" onClick={() => void handleDisconnect()}>
              Se déconnecter
            </button>
            <div className="credential-field">
              <label htmlFor="sync-mode">Mode de synchronisation</label>
              <select
                id="sync-mode"
                value={syncMode}
                onChange={(event) => void handleSyncModeChange(event.target.value as SyncMode)}
              >
                <option value="manual">Manuel</option>
                <option value="automatic">Automatique (~1 min)</option>
                <option value="realtime">Temps réel (push + repli ~5 s)</option>
              </select>
            </div>
            {syncModeError ? <small className="credential-test-error">{syncModeError}</small> : null}
            <button
              type="button"
              className="compact-command primary-soft"
              disabled={pushState.status === "pushing"}
              onClick={() => void handlePush()}
            >
              Pousser les événements locaux
            </button>
            {pushState.status === "pushing" ? <small>Envoi en cours…</small> : null}
            {pushState.status === "done" ? (
              <small className="credential-test-success">
                {pushState.summary.pushedCount} événement(s) envoyé(s) ·{" "}
                {pushState.summary.acceptedCount} nouveau(x) côté serveur
              </small>
            ) : null}
            {pushState.status === "error" ? (
              <small className="credential-test-error">{pushState.message}</small>
            ) : null}
            <button
              type="button"
              className="compact-command primary-soft"
              disabled={pullState.status === "pulling"}
              onClick={() => void handlePull()}
            >
              Récupérer les événements
            </button>
            {pullState.status === "pulling" ? <small>Récupération en cours…</small> : null}
            {pullState.status === "done" ? (
              <small className="credential-test-success">
                {pullState.summary.receivedCount} événement(s) reçu(s) ·{" "}
                {pullState.summary.appliedCount} appliqué(s) ·{" "}
                {pullState.summary.recordedCount} enregistré(s)
              </small>
            ) : null}
            {pullState.status === "error" ? (
              <small className="credential-test-error">{pullState.message}</small>
            ) : null}
          </div>
        ) : (
          <>
            <div className="credential-field">
              <label htmlFor="sync-base-url">URL du serveur</label>
              <input
                id="sync-base-url"
                type="text"
                placeholder="http://mon-serveur:8787"
                value={baseUrlDraft}
                autoComplete="off"
                onChange={(event) => setBaseUrlDraft(event.target.value)}
              />
            </div>
            <div className="credential-field">
              <label htmlFor="sync-invite-code">Code d&apos;invitation</label>
              <input
                id="sync-invite-code"
                type="text"
                value={inviteCodeDraft}
                autoComplete="off"
                onChange={(event) => setInviteCodeDraft(event.target.value)}
              />
            </div>
            <div className="credential-field">
              <label htmlFor="sync-label">Nom de cette installation</label>
              <input
                id="sync-label"
                type="text"
                value={labelDraft}
                autoComplete="off"
                onChange={(event) => setLabelDraft(event.target.value)}
              />
            </div>
            <button
              type="button"
              className="compact-command"
              disabled={joining || baseUrlDraft.trim().length === 0 || inviteCodeDraft.trim().length === 0}
              onClick={() => void handleJoin()}
            >
              Rejoindre
            </button>
            {joinError ? <small className="credential-test-error">{joinError}</small> : null}
          </>
        )
      ) : null}
    </div>
  );
}

type SyncConflictsLoadState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "loaded"; conflicts: SyncConflictSummary[] }
  | { status: "error"; message: string };

/// Conflicts `pull_remote_events` queued instead of overwriting an
/// unsynced local change with a concurrent remote one -- see
/// `apply_remote_events`'s conflict detection in `storage.rs`. Resolving
/// one is a deliberate human decision (keep the local edit, or apply the
/// remote one now), never automatic.
export function SyncConflictsPanel({ projectId }: { projectId: string | null }) {
  const [loadState, setLoadState] = useState<SyncConflictsLoadState>({ status: "idle" });
  const [resolvingId, setResolvingId] = useState<string | null>(null);
  const [resolveError, setResolveError] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauriRuntime() || !projectId) {
      return;
    }

    let cancelled = false;

    async function loadConflicts() {
      setLoadState({ status: "loading" });

      try {
        const conflicts = await listPendingSyncConflicts(projectId as string);
        if (!cancelled) {
          setLoadState({ status: "loaded", conflicts });
        }
      } catch (error) {
        if (!cancelled) {
          setLoadState({
            status: "error",
            message: error instanceof Error ? error.message : String(error)
          });
        }
      }
    }

    void loadConflicts();

    return () => {
      cancelled = true;
    };
  }, [projectId]);

  async function handleResolve(conflict: SyncConflictSummary, resolution: "keepLocal" | "keepRemote") {
    if (!projectId) {
      return;
    }

    setResolvingId(conflict.id);
    setResolveError(null);

    try {
      const result = await resolveSyncConflict(projectId, conflict.id, resolution);
      if (result) {
        setLoadState((current) =>
          current.status === "loaded"
            ? {
                status: "loaded",
                conflicts: current.conflicts.filter((item) => item.id !== conflict.id)
              }
            : current
        );
      } else {
        setResolveError("Indisponible en prévisualisation web.");
      }
    } catch (error) {
      setResolveError(error instanceof Error ? error.message : String(error));
    } finally {
      setResolvingId(null);
    }
  }

  return (
    <div className="integration-credentials" aria-label="Conflits de synchronisation">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Conflits</p>
          <h3>Conflits de synchronisation</h3>
        </div>
        <AlertTriangle size={20} aria-hidden="true" />
      </div>
      <p className="credentials-note">
        Une modification locale pas encore poussée et une modification distante ont touché la
        même donnée. Choisissez laquelle conserver — la décision elle-même est journalisée,
        comme toute autre action de cette application.
      </p>

      {!isTauriRuntime() ? (
        <p className="credentials-note">
          Indisponible en prévisualisation web — ouvrez l&apos;application de bureau pour
          résoudre les conflits.
        </p>
      ) : null}

      {isTauriRuntime() && !projectId ? (
        <p className="credentials-note">Aucun projet actif.</p>
      ) : null}

      {isTauriRuntime() && projectId ? (
        <>
          {loadState.status === "loading" ? (
            <p className="credentials-note">Chargement…</p>
          ) : null}
          {loadState.status === "error" ? (
            <small className="credential-test-error">{loadState.message}</small>
          ) : null}

          {loadState.status === "loaded" ? (
            loadState.conflicts.length === 0 ? (
              <div className="empty-local-project">
                <span>Aucun conflit en attente</span>
              </div>
            ) : (
              <div className="local-export-list" aria-label="Liste des conflits">
                {loadState.conflicts.map((conflict) => (
                  <div className="local-project-row" key={conflict.id}>
                    <div>
                      <strong>{conflict.entityKey}</strong>
                      <small>
                        Local : {conflict.localEventType} · Distant : {conflict.remoteEventType} (
                        {conflict.remoteInstallationId})
                      </small>
                    </div>
                    <button
                      type="button"
                      className="compact-command"
                      disabled={resolvingId === conflict.id}
                      onClick={() => void handleResolve(conflict, "keepLocal")}
                    >
                      Garder local
                    </button>
                    <button
                      type="button"
                      className="compact-command primary-soft"
                      disabled={resolvingId === conflict.id}
                      onClick={() => void handleResolve(conflict, "keepRemote")}
                    >
                      Garder distant
                    </button>
                  </div>
                ))}
              </div>
            )
          ) : null}
          {resolveError ? <small className="credential-test-error">{resolveError}</small> : null}
        </>
      ) : null}
    </div>
  );
}

type SyncPresenceLoadState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "loaded"; entries: PresenceEntry[] }
  | { status: "error"; message: string };

const PRESENCE_REFRESH_INTERVAL_MS = 30_000;

/**
 * Shows which other installations joined to this project have recently
 * checked in. Deliberately independent of SyncPanel's sync-mode interval:
 * an organizer on "manual" sync should still show up as present while the
 * app is open, so this sends its own heartbeat on a fixed cadence rather
 * than piggybacking on push/pull.
 */
export function SyncPresencePanel({ projectId }: { projectId: string | null }) {
  const [loadState, setLoadState] = useState<SyncPresenceLoadState>({ status: "idle" });

  const refresh = useCallback(async () => {
    if (!projectId) {
      return;
    }

    try {
      await sendSyncPresenceHeartbeat(projectId);
      const entries = await listSyncPresence(projectId);
      setLoadState({ status: "loaded", entries });
    } catch (error) {
      setLoadState({
        status: "error",
        message: error instanceof Error ? error.message : String(error)
      });
    }
  }, [projectId]);

  useEffect(() => {
    if (!isTauriRuntime() || !projectId) {
      return;
    }

    setLoadState({ status: "loading" });
    void refresh();

    const intervalId = window.setInterval(() => {
      void refresh();
    }, PRESENCE_REFRESH_INTERVAL_MS);

    return () => {
      window.clearInterval(intervalId);
    };
  }, [refresh, projectId]);

  return (
    <div className="integration-credentials" aria-label="Présence des installations">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Présence</p>
          <h3>Installations connectées</h3>
        </div>
        <Users size={20} aria-hidden="true" />
      </div>
      <p className="credentials-note">
        Liste des installations ayant rejoint ce projet et la dernière fois qu&apos;elles se sont
        signalées actives — indépendant du mode de synchronisation choisi.
      </p>

      {!isTauriRuntime() ? (
        <p className="credentials-note">
          Indisponible en prévisualisation web — ouvrez l&apos;application de bureau pour voir la
          présence des autres installations.
        </p>
      ) : null}

      {isTauriRuntime() && !projectId ? (
        <p className="credentials-note">Aucun projet actif.</p>
      ) : null}

      {isTauriRuntime() && projectId ? (
        <>
          {loadState.status === "loading" ? (
            <p className="credentials-note">Chargement…</p>
          ) : null}
          {loadState.status === "error" ? (
            <small className="credential-test-error">{loadState.message}</small>
          ) : null}

          {loadState.status === "loaded" ? (
            <div className="local-export-list" aria-label="Liste des installations">
              {loadState.entries.map((entry) => (
                <div className="local-project-row" key={entry.label}>
                  <div>
                    <strong>{entry.label}</strong>
                    <small>
                      {entry.lastSeenAt
                        ? `Vu(e) à ${new Date(entry.lastSeenAt).toLocaleTimeString()}`
                        : "Jamais connecté"}
                    </small>
                  </div>
                </div>
              ))}
            </div>
          ) : null}
        </>
      ) : null}
    </div>
  );
}

type DiagnosticsLoadState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "loaded"; bundle: DiagnosticsBundle }
  | { status: "error"; message: string };

type DiagnosticsExportState =
  | { status: "idle" }
  | { status: "exporting" }
  | { status: "done"; summary: LocalExportSummary }
  | { status: "error"; message: string };

const diagnosticsIntegrationLabels: Record<string, string> = {
  twitch: "Twitch",
  youtube: "YouTube",
  obs: "OBS WebSocket",
  sync: "Synchronisation"
};

export function DiagnosticsPanel() {
  const [loadState, setLoadState] = useState<DiagnosticsLoadState>({ status: "idle" });
  const [exportState, setExportState] = useState<DiagnosticsExportState>({ status: "idle" });

  async function handleLoad() {
    setLoadState({ status: "loading" });

    try {
      const bundle = await getDiagnosticsBundle();
      if (bundle) {
        setLoadState({ status: "loaded", bundle });
      } else {
        setLoadState({ status: "error", message: "Indisponible en prévisualisation web." });
      }
    } catch (error) {
      setLoadState({
        status: "error",
        message: error instanceof Error ? error.message : String(error)
      });
    }
  }

  async function handleExport() {
    setExportState({ status: "exporting" });

    try {
      const summary = await exportDiagnosticsBundle();
      if (summary) {
        setExportState({ status: "done", summary });
      } else {
        setExportState({ status: "error", message: "Indisponible en prévisualisation web." });
      }
    } catch (error) {
      setExportState({
        status: "error",
        message: error instanceof Error ? error.message : String(error)
      });
    }
  }

  return (
    <div className="integration-credentials" aria-label="Pack de diagnostics">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Support</p>
          <h3>Pack de diagnostics</h3>
        </div>
        <Activity size={20} aria-hidden="true" />
      </div>
      <p className="credentials-note">
        Génère un instantané non sensible de l&apos;état de l&apos;application (version,
        plateforme, compteurs de base de données, intégrations configurées ou non) à partager
        avec le support. Ne contient jamais de secret, de jeton ou de chemin de fichier local.
      </p>

      {!isTauriRuntime() ? (
        <p className="credentials-note">
          Indisponible en prévisualisation web — ouvrez l&apos;application de bureau pour générer
          un pack de diagnostics.
        </p>
      ) : null}

      {isTauriRuntime() ? (
        <div className="credential-test-row">
          <button
            type="button"
            className="compact-command"
            disabled={loadState.status === "loading"}
            onClick={() => void handleLoad()}
          >
            Afficher
          </button>
          <button
            type="button"
            className="compact-command primary-soft"
            disabled={exportState.status === "exporting"}
            onClick={() => void handleExport()}
          >
            Exporter
          </button>
          {exportState.status === "exporting" ? <small>Export en cours…</small> : null}
          {exportState.status === "done" ? (
            <small className="credential-test-success">
              {exportState.summary.fileName} ({Math.ceil(exportState.summary.bytes / 1024)} Ko)
            </small>
          ) : null}
          {exportState.status === "error" ? (
            <small className="credential-test-error">{exportState.message}</small>
          ) : null}
        </div>
      ) : null}

      {loadState.status === "loading" ? <p className="credentials-note">Chargement…</p> : null}
      {loadState.status === "error" ? (
        <small className="credential-test-error">{loadState.message}</small>
      ) : null}
      {loadState.status === "loaded" ? (
        <div className="credential-test-row" aria-label="Résumé des diagnostics">
          <span>
            v{loadState.bundle.appVersion} · {loadState.bundle.platform}/{loadState.bundle.arch} ·
            schéma {loadState.bundle.schemaVersion}/{loadState.bundle.latestSchemaVersion}
          </span>
          <span>
            {loadState.bundle.projectCount} projet(s) · {loadState.bundle.participantCount}{" "}
            participant(s) · {loadState.bundle.eventCount} événement(s)
          </span>
          <span>
            {loadState.bundle.integrations
              .map(
                (integration) =>
                  `${diagnosticsIntegrationLabels[integration.namespace] ?? integration.namespace}: ${
                    integration.configured ? "configuré" : "non configuré"
                  }`
              )
              .join(" · ")}
          </span>
        </div>
      ) : null}
    </div>
  );
}

const acquisitionModeLabels: Record<AcquisitionMode, string> = {
  direct: "Direct (Twitch/YouTube intégré)",
  streamerbot: "Streamer.bot",
  mixitup: "Mix It Up"
};

/// UX-R11: which tool this *installation* (this machine only, never
/// synced -- mission §21) expects to relay chat/queue commands from.
/// Purely a label today: it doesn't yet gate which commands the local
/// HTTP API accepts, it just tells the rest of the UI (and, later,
/// support diagnostics) what the organizer says they're using.
export function InstallationSettingsPanel() {
  const [mode, setMode] = useState<AcquisitionMode | null>(null);
  const [saveNote, setSaveNote] = useState<string | null>(null);

  useEffect(() => {
    void getInstallationAcquisitionMode().then((value) => {
      if (value) {
        setMode(value);
      }
    });
  }, []);

  async function handleChange(nextMode: AcquisitionMode) {
    setMode(nextMode);
    const result = await setInstallationAcquisitionMode(nextMode);
    setSaveNote(
      result
        ? `Source réglée sur ${acquisitionModeLabels[result]}`
        : "Indisponible en prévisualisation web."
    );
  }

  return (
    <div className="integration-credentials" aria-label="Mon installation">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Installation</p>
          <h3>Mon installation</h3>
        </div>
        <Wrench size={20} aria-hidden="true" />
      </div>
      <p className="credentials-note">
        Quelle source cette installation utilise pour recevoir les commandes de chat et de file
        d&apos;attente : la lecture directe intégrée, ou un outil d&apos;automatisation externe
        (Streamer.bot, Mix It Up) qui relaie ses commandes via l&apos;API locale
        (<code>http://127.0.0.1:4243</code>, jamais exposée au réseau). Ce réglage reste sur
        cette machine, il n&apos;est jamais synchronisé avec les autres organisateurs.
      </p>
      <div className="segmented-control" aria-label="Source d'acquisition">
        {(Object.entries(acquisitionModeLabels) as [AcquisitionMode, string][]).map(
          ([value, label]) => (
            <button
              key={value}
              type="button"
              className={mode === value ? "selected" : ""}
              onClick={() => void handleChange(value)}
            >
              {label}
            </button>
          )
        )}
      </div>
      {saveNote ? <small className="credential-test-success">{saveNote}</small> : null}
    </div>
  );
}

type PublicViewPublishState =
  | { status: "idle" }
  | { status: "publishing" }
  | { status: "done"; url: string }
  | { status: "error"; message: string };

interface PublicViewPanelProps {
  leaderboard: LeaderboardRow[];
  projectName: string;
  projectId: string | null;
}

export function PublicViewPanel({ leaderboard, projectName, projectId }: PublicViewPanelProps) {
  const [publishState, setPublishState] = useState<PublicViewPublishState>({ status: "idle" });

  async function handlePublish() {
    if (!projectId) {
      return;
    }

    setPublishState({ status: "publishing" });

    try {
      const snapshot: PublicSnapshot = {
        projectName,
        generatedAt: new Date().toISOString(),
        leaderboard: leaderboard.map((row) => ({
          displayName: row.displayName,
          played: row.played,
          wins: row.wins,
          draws: row.draws,
          losses: row.losses,
          points: row.points,
          winRate: row.winRate
        }))
      };
      const url = await publishPublicSnapshot(projectId, snapshot);
      if (url) {
        setPublishState({ status: "done", url });
      } else {
        setPublishState({ status: "error", message: "Indisponible en prévisualisation web." });
      }
    } catch (error) {
      setPublishState({
        status: "error",
        message: error instanceof Error ? error.message : String(error)
      });
    }
  }

  return (
    <div className="integration-credentials" aria-label="Vue publique">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Public</p>
          <h3>Vue publique du classement</h3>
        </div>
        <Eye size={20} aria-hidden="true" />
      </div>
      <p className="credentials-note">
        Publie un classement en lecture seule sur votre serveur de synchronisation
        auto-hébergé, accessible sans jeton d&apos;accès. Ne contient que le nom des
        participants et leurs statistiques — aucun identifiant de plateforme, jeton ou
        information privée d&apos;organisateur. Nécessite un serveur de synchronisation
        déjà connecté ci-dessus.
      </p>

      {!isTauriRuntime() ? (
        <p className="credentials-note">
          Indisponible en prévisualisation web — ouvrez l&apos;application de bureau pour
          publier une vue publique.
        </p>
      ) : null}

      {isTauriRuntime() && !projectId ? (
        <p className="credentials-note">Aucun projet actif.</p>
      ) : null}

      {isTauriRuntime() && projectId ? (
        <div className="credential-test-row">
          <button
            type="button"
            className="compact-command primary-soft"
            disabled={publishState.status === "publishing" || leaderboard.length === 0}
            onClick={() => void handlePublish()}
          >
            Publier
          </button>
          {publishState.status === "publishing" ? <small>Publication en cours…</small> : null}
          {publishState.status === "done" ? (
            <small className="credential-test-success">{publishState.url}</small>
          ) : null}
          {publishState.status === "error" ? (
            <small className="credential-test-error">{publishState.message}</small>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}

type SeasonsLoadState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "loaded"; seasons: SeasonSummary[] }
  | { status: "error"; message: string };

type SeasonsDuplicateState =
  | { status: "idle" }
  | { status: "duplicating"; sourceSeasonId: string }
  | { status: "done"; summary: DuplicateSeasonSummary }
  | { status: "error"; message: string };

interface SeasonsPanelProps {
  projectId: string | null;
}

export function SeasonsPanel({ projectId }: SeasonsPanelProps) {
  const [loadState, setLoadState] = useState<SeasonsLoadState>({ status: "idle" });
  const [nameDrafts, setNameDrafts] = useState<Record<string, string>>({});
  const [duplicateState, setDuplicateState] = useState<SeasonsDuplicateState>({ status: "idle" });

  useEffect(() => {
    if (!isTauriRuntime() || !projectId) {
      return;
    }

    let cancelled = false;

    async function loadSeasons() {
      setLoadState({ status: "loading" });

      try {
        const seasons = await listProjectSeasons(projectId as string);
        if (!cancelled) {
          setLoadState({ status: "loaded", seasons });
        }
      } catch (error) {
        if (!cancelled) {
          setLoadState({
            status: "error",
            message: error instanceof Error ? error.message : String(error)
          });
        }
      }
    }

    void loadSeasons();

    return () => {
      cancelled = true;
    };
  }, [projectId]);

  async function handleDuplicate(season: SeasonSummary) {
    if (!projectId) {
      return;
    }

    const draftName = nameDrafts[season.id]?.trim() || `${season.name} (copie)`;
    setDuplicateState({ status: "duplicating", sourceSeasonId: season.id });

    try {
      const summary = await duplicateSeason(projectId, season.id, draftName);
      if (summary) {
        setDuplicateState({ status: "done", summary });
        const seasons = await listProjectSeasons(projectId);
        setLoadState({ status: "loaded", seasons });
      } else {
        setDuplicateState({ status: "error", message: "Indisponible en prévisualisation web." });
      }
    } catch (error) {
      setDuplicateState({
        status: "error",
        message: error instanceof Error ? error.message : String(error)
      });
    }
  }

  return (
    <div className="integration-credentials" aria-label="Saisons">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Saisons</p>
          <h3>Saisons du projet</h3>
        </div>
        <GitBranch size={20} aria-hidden="true" />
      </div>
      <p className="credentials-note">
        Duplique les règles d&apos;inscription et les commandes de chat d&apos;une saison
        existante vers une nouvelle saison, sans copier ses matchs ni son historique.
      </p>

      {!isTauriRuntime() ? (
        <p className="credentials-note">
          Indisponible en prévisualisation web — ouvrez l&apos;application de bureau pour gérer
          les saisons.
        </p>
      ) : null}

      {isTauriRuntime() && !projectId ? (
        <p className="credentials-note">Créez d&apos;abord un projet local.</p>
      ) : null}

      {loadState.status === "loading" ? <p className="credentials-note">Chargement…</p> : null}
      {loadState.status === "error" ? (
        <small className="credential-test-error">{loadState.message}</small>
      ) : null}

      {loadState.status === "loaded" ? (
        <div className="local-export-list" aria-label="Liste des saisons">
          {loadState.seasons.length === 0 ? (
            <div className="empty-local-project">
              <span>Aucune saison</span>
            </div>
          ) : (
            loadState.seasons.map((season) => (
              <div className="local-project-row" key={season.id}>
                <div>
                  <strong>{season.name}</strong>
                  <small>{season.status}</small>
                </div>
                <input
                  type="text"
                  aria-label={`Nom de la copie de ${season.name}`}
                  placeholder={`${season.name} (copie)`}
                  value={nameDrafts[season.id] ?? ""}
                  onChange={(event) =>
                    setNameDrafts((current) => ({ ...current, [season.id]: event.target.value }))
                  }
                />
                <button
                  type="button"
                  className="compact-command"
                  disabled={
                    duplicateState.status === "duplicating" &&
                    duplicateState.sourceSeasonId === season.id
                  }
                  onClick={() => void handleDuplicate(season)}
                >
                  Dupliquer
                </button>
              </div>
            ))
          )}
        </div>
      ) : null}

      {duplicateState.status === "done" ? (
        <small className="credential-test-success">
          Saison « {duplicateState.summary.seasonName} » créée.
        </small>
      ) : null}
      {duplicateState.status === "error" ? (
        <small className="credential-test-error">{duplicateState.message}</small>
      ) : null}
    </div>
  );
}

type DuelRuleCatalogLoadState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "loaded"; rules: DuelRuleSummary[] }
  | { status: "error"; message: string };

interface DuelRuleCatalogPanelProps {
  projectId: string | null;
}

// Requested after launch: the organizer's own catalog of duel rule
// variants (e.g. "Best of 1", "Draft restreint") -- this app has no idea
// what game-specific rules a given tournament actually uses, so the
// catalog is entirely organizer-defined rather than a hardcoded list. See
// storage::create_duel_rule and the duel workflow panel that draws from
// this catalog.
export function DuelRuleCatalogPanel({ projectId }: DuelRuleCatalogPanelProps) {
  const [loadState, setLoadState] = useState<DuelRuleCatalogLoadState>({ status: "idle" });
  const [nameDraft, setNameDraft] = useState("");
  const [descriptionDraft, setDescriptionDraft] = useState("");
  const [mutation, setMutation] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    if (!projectId) {
      return;
    }

    setLoadState({ status: "loading" });

    try {
      const rules = await listProjectDuelRules(projectId);
      setLoadState({ status: "loaded", rules });
    } catch (error) {
      setLoadState({
        status: "error",
        message: error instanceof Error ? error.message : String(error)
      });
    }
  }, [projectId]);

  useEffect(() => {
    if (!isTauriRuntime() || !projectId) {
      return;
    }

    void refresh();
  }, [projectId, refresh]);

  async function handleCreate() {
    if (!projectId || nameDraft.trim().length === 0) {
      return;
    }

    try {
      const rule = await createDuelRule(projectId, nameDraft.trim(), descriptionDraft.trim() || null);

      if (rule) {
        setNameDraft("");
        setDescriptionDraft("");
        setMutation(`Règle « ${rule.name} » ajoutée`);
        await refresh();
      } else {
        setMutation("Indisponible en prévisualisation web.");
      }
    } catch (error) {
      setMutation(error instanceof Error ? error.message : String(error));
    }
  }

  async function handleDelete(rule: DuelRuleSummary) {
    if (!projectId) {
      return;
    }

    try {
      const deleted = await deleteDuelRule(projectId, rule.id);

      if (deleted) {
        setMutation(`Règle « ${rule.name} » supprimée`);
        await refresh();
      } else {
        setMutation("Indisponible en prévisualisation web.");
      }
    } catch (error) {
      setMutation(error instanceof Error ? error.message : String(error));
    }
  }

  return (
    <div className="integration-credentials" aria-label="Catalogue de règles de duel">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Duel</p>
          <h3>Catalogue de règles</h3>
        </div>
        <Shuffle size={20} aria-hidden="true" />
      </div>
      <p className="credentials-note">
        Les règles que le tirage de duel pourra piocher au hasard, ou que vous pourrez choisir
        manuellement. PoolAuPot ne connaît pas vos règles de jeu — définissez-les ici.
      </p>

      {!isTauriRuntime() ? (
        <p className="credentials-note">
          Indisponible en prévisualisation web — ouvrez l&apos;application de bureau pour gérer
          le catalogue de règles.
        </p>
      ) : null}

      {isTauriRuntime() && !projectId ? (
        <p className="credentials-note">Créez d&apos;abord un projet local.</p>
      ) : null}

      {isTauriRuntime() && projectId ? (
        <>
          <div className="credential-field">
            <label htmlFor="duel-rule-name">Nom de la règle</label>
            <input
              id="duel-rule-name"
              type="text"
              value={nameDraft}
              onChange={(event) => setNameDraft(event.target.value)}
            />
          </div>
          <div className="credential-field">
            <label htmlFor="duel-rule-description">Description (optionnelle)</label>
            <input
              id="duel-rule-description"
              type="text"
              value={descriptionDraft}
              onChange={(event) => setDescriptionDraft(event.target.value)}
            />
          </div>
          <button
            type="button"
            className="compact-command primary-soft"
            disabled={nameDraft.trim().length === 0}
            onClick={() => void handleCreate()}
          >
            Ajouter la règle
          </button>

          {loadState.status === "loading" ? (
            <p className="credentials-note">Chargement…</p>
          ) : null}
          {loadState.status === "error" ? (
            <small className="credential-test-error">{loadState.message}</small>
          ) : null}

          {loadState.status === "loaded" ? (
            <div className="local-export-list" aria-label="Liste des règles de duel">
              {loadState.rules.length === 0 ? (
                <div className="empty-local-project">
                  <span>Aucune règle -- le tirage de duel restera bloqué à l&apos;étape règle</span>
                </div>
              ) : (
                loadState.rules.map((rule) => (
                  <div className="local-project-row" key={rule.id}>
                    <div>
                      <strong>{rule.name}</strong>
                      {rule.description ? <small>{rule.description}</small> : null}
                    </div>
                    <button
                      type="button"
                      className="icon-only-command danger"
                      onClick={() => void handleDelete(rule)}
                      title={`Supprimer la règle ${rule.name}`}
                      aria-label={`Supprimer la règle ${rule.name}`}
                    >
                      <Trash2 size={16} />
                    </button>
                  </div>
                ))
              )}
            </div>
          ) : null}

          {mutation ? <small className="credential-test-success">{mutation}</small> : null}
        </>
      ) : null}
    </div>
  );
}

type TemplatesLoadState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "loaded"; templates: LocalExportSummary[] }
  | { status: "error"; message: string };

type TemplatesExportState =
  | { status: "idle" }
  | { status: "exporting" }
  | { status: "done"; summary: ExportTemplateSummary }
  | { status: "error"; message: string };

type TemplatesImportState =
  | { status: "idle" }
  | { status: "importing"; fileName: string }
  | { status: "done"; summary: ImportTemplateSummary }
  | { status: "error"; message: string };

interface TemplatesPanelProps {
  projectId: string | null;
  projectName: string;
  onProjectCreated(projectId: string): void;
}

export function TemplatesPanel({ projectId, projectName, onProjectCreated }: TemplatesPanelProps) {
  const [loadState, setLoadState] = useState<TemplatesLoadState>({ status: "idle" });
  const [exportState, setExportState] = useState<TemplatesExportState>({ status: "idle" });
  const [importState, setImportState] = useState<TemplatesImportState>({ status: "idle" });
  const [nameDrafts, setNameDrafts] = useState<Record<string, string>>({});

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }

    let cancelled = false;

    async function loadTemplates() {
      setLoadState({ status: "loading" });

      try {
        const templates = await listLocalProjectTemplates();
        if (!cancelled) {
          setLoadState({ status: "loaded", templates });
        }
      } catch (error) {
        if (!cancelled) {
          setLoadState({
            status: "error",
            message: error instanceof Error ? error.message : String(error)
          });
        }
      }
    }

    void loadTemplates();

    return () => {
      cancelled = true;
    };
  }, []);

  async function refreshTemplates() {
    try {
      const templates = await listLocalProjectTemplates();
      setLoadState({ status: "loaded", templates });
    } catch {
      // Keep whatever was already shown -- the export state above already
      // reports the actual error to the user.
    }
  }

  async function handleExport() {
    if (!projectId) {
      return;
    }

    setExportState({ status: "exporting" });

    try {
      const summary = await exportProjectTemplate(projectId);
      if (summary) {
        setExportState({ status: "done", summary });
        await refreshTemplates();
      } else {
        setExportState({ status: "error", message: "Indisponible en prévisualisation web." });
      }
    } catch (error) {
      setExportState({
        status: "error",
        message: error instanceof Error ? error.message : String(error)
      });
    }
  }

  async function handleImport(template: LocalExportSummary) {
    const draftName = nameDrafts[template.fileName]?.trim() || `${projectName} (copie)`;
    setImportState({ status: "importing", fileName: template.fileName });

    try {
      const summary = await importLocalProjectTemplate(template.fileName, draftName);
      if (summary) {
        setImportState({ status: "done", summary });
        onProjectCreated(summary.projectId);
      } else {
        setImportState({ status: "error", message: "Indisponible en prévisualisation web." });
      }
    } catch (error) {
      setImportState({
        status: "error",
        message: error instanceof Error ? error.message : String(error)
      });
    }
  }

  return (
    <div className="integration-credentials" aria-label="Modèles de projet">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Modèles</p>
          <h3>Modèles de projet</h3>
        </div>
        <Save size={20} aria-hidden="true" />
      </div>
      <p className="credentials-note">
        Exporte les réglages réutilisables du projet actif (classement, normalisation,
        règles d&apos;automation, commandes de chat de la saison principale) dans un
        modèle, puis crée un nouveau projet indépendant à partir d&apos;un modèle — sans
        jamais copier participants, matchs ou historique.
      </p>

      {!isTauriRuntime() ? (
        <p className="credentials-note">
          Indisponible en prévisualisation web — ouvrez l&apos;application de bureau pour
          gérer les modèles.
        </p>
      ) : null}

      {isTauriRuntime() ? (
        <div className="credential-test-row">
          <button
            type="button"
            className="compact-command primary-soft"
            disabled={exportState.status === "exporting" || !projectId}
            onClick={() => void handleExport()}
          >
            Exporter comme modèle
          </button>
          {exportState.status === "exporting" ? <small>Export en cours…</small> : null}
          {exportState.status === "done" ? (
            <small className="credential-test-success">
              {exportState.summary.templateName} · {Math.ceil(exportState.summary.bytes / 1024)} Ko
            </small>
          ) : null}
          {exportState.status === "error" ? (
            <small className="credential-test-error">{exportState.message}</small>
          ) : null}
        </div>
      ) : null}

      {loadState.status === "loaded" ? (
        <div className="local-export-list" aria-label="Modèles locaux">
          {loadState.templates.length === 0 ? (
            <div className="empty-local-project">
              <span>Aucun modèle local</span>
            </div>
          ) : (
            loadState.templates.map((template) => (
              <div className="local-project-row" key={template.fileName}>
                <div>
                  <strong>{template.fileName}</strong>
                  <small>{Math.ceil(template.bytes / 1024)} Ko</small>
                </div>
                <input
                  type="text"
                  aria-label={`Nom du projet créé depuis ${template.fileName}`}
                  placeholder={`${projectName} (copie)`}
                  value={nameDrafts[template.fileName] ?? ""}
                  onChange={(event) =>
                    setNameDrafts((current) => ({
                      ...current,
                      [template.fileName]: event.target.value
                    }))
                  }
                />
                <button
                  type="button"
                  className="compact-command"
                  disabled={
                    importState.status === "importing" &&
                    importState.fileName === template.fileName
                  }
                  onClick={() => void handleImport(template)}
                >
                  Créer un projet
                </button>
              </div>
            ))
          )}
        </div>
      ) : null}
      {loadState.status === "error" ? (
        <small className="credential-test-error">{loadState.message}</small>
      ) : null}

      {importState.status === "done" ? (
        <small className="credential-test-success">
          Projet « {importState.summary.projectName} » créé.
        </small>
      ) : null}
      {importState.status === "error" ? (
        <small className="credential-test-error">{importState.message}</small>
      ) : null}
    </div>
  );
}

interface DrawWorkbenchProps {
  preview: DrawPreview;
  drawConfig: DrawConfig;
  drawStructureMode: DrawStructureMode;
  structuredDrawPlanId: string;
  structuredDrawPlans: StructuredDrawPlan[];
  structuredDrawBlocks: StructuredDrawBlockView[];
  drawAudit: DrawAudit | null;
  drawAuditMode: DrawMode | null;
  drawPersistenceNote: DrawPersistenceNote | null;
  drawAuditExportSummary: ExportOfficialDrawAuditSummary | null;
  selectedNames: string[];
  officialDrawHistory: OfficialDrawReplayItem[];
  localAuditExports: LocalExportSummary[];
  selectedReplayItem: OfficialDrawReplayItem | null;
  diceExpression: string;
  diceExpressionPresets: string[];
  diceAudit: DiceRollAudit | null;
  onConfigChange(config: DrawConfig): void;
  onDiceExpressionChange(expression: string): void;
  onRollDice(): void;
  onRunTestDraw(): void;
  onRunOfficialDraw(): void;
  onDrawStructureModeChange(mode: DrawStructureMode): void;
  onStructuredDrawPlanChange(planId: string): void;
  onExportOfficialDrawAudit(snapshotId: string): void;
  onOpenOfficialDrawAuditExport(fileName: string): void;
  onSelectOfficialDraw(snapshotId: string): void;
  canRecordOfficialDraw: boolean;
  diceEnabled: boolean;
}

// UX-R9: humanized errors keep the raw technical string available on
// demand instead of discarding it -- an organizer chasing a real bug
// still needs the exact detail for a support report.
function DiagnosticDetailToggle({ detail }: { detail: string }) {
  const [revealed, setRevealed] = useState(false);

  return (
    <span className="diagnostic-detail-toggle">
      <button type="button" className="link-button" onClick={() => setRevealed((value) => !value)}>
        {revealed ? "Masquer le diagnostic" : "Afficher le diagnostic"}
      </button>
      {revealed ? <code>{detail}</code> : null}
    </span>
  );
}

function DrawWorkbench({
  preview,
  drawConfig,
  drawStructureMode,
  structuredDrawPlanId,
  structuredDrawPlans,
  structuredDrawBlocks,
  drawAudit,
  drawAuditMode,
  drawPersistenceNote,
  drawAuditExportSummary,
  selectedNames,
  officialDrawHistory,
  localAuditExports,
  selectedReplayItem,
  diceExpression,
  diceExpressionPresets,
  diceAudit,
  onConfigChange,
  onDiceExpressionChange,
  onRollDice,
  onRunTestDraw,
  onRunOfficialDraw,
  onDrawStructureModeChange,
  onStructuredDrawPlanChange,
  onExportOfficialDrawAudit,
  onOpenOfficialDrawAuditExport,
  onSelectOfficialDraw,
  canRecordOfficialDraw,
  diceEnabled
}: DrawWorkbenchProps) {
  const topCandidates = preview.candidates
    .filter((candidate) => candidate.eligible)
    .sort((a, b) => b.weight - a.weight)
    .slice(0, 5);

  return (
    <article className="panel draw-panel" id="draw">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Tirage</p>
          <h2>Moteur pondéré</h2>
        </div>
        <Shuffle size={22} aria-hidden="true" />
      </div>

      <div className="control-row">
        <label>
          Places
          <input
            type="number"
            min={1}
            max={8}
            value={drawConfig.selectedCount}
            disabled={drawStructureMode === "structured"}
            onChange={(event) =>
              onConfigChange({
                ...drawConfig,
                selectedCount: Number(event.target.value)
              })
            }
          />
        </label>
        <label>
          Cooldown
          <input
            type="number"
            min={0}
            max={12}
            value={drawConfig.cooldownRounds}
            onChange={(event) =>
              onConfigChange({
                ...drawConfig,
                cooldownRounds: Number(event.target.value)
              })
            }
          />
        </label>
        <label className="toggle-row compact">
          <input
            type="checkbox"
            checked={drawConfig.preventImmediateRepeat}
            onChange={(event) =>
              onConfigChange({
                ...drawConfig,
                preventImmediateRepeat: event.target.checked
              })
            }
          />
          Anti-répétition
        </label>
      </div>

      <div className="structured-draw-controls">
        <label className="toggle-row compact">
          <input
            type="checkbox"
            checked={drawStructureMode === "structured"}
            onChange={(event) =>
              onDrawStructureModeChange(event.target.checked ? "structured" : "single")
            }
          />
          Blocs secondaires
        </label>
        <label>
          Plan
          <select
            value={structuredDrawPlanId}
            disabled={drawStructureMode !== "structured"}
            onChange={(event) => onStructuredDrawPlanChange(event.target.value)}
          >
            {structuredDrawPlans.map((plan) => (
              <option key={plan.id} value={plan.id}>
                {plan.label}
              </option>
            ))}
          </select>
        </label>
      </div>

      <div className="draw-mode-actions" aria-label="Actions de tirage">
        <button
          type="button"
          className="compact-command"
          onClick={onRunTestDraw}
          title="Simuler sans enregistrer en SQLite"
          aria-label="Simuler un tirage de test"
        >
          <Shuffle size={16} />
          <span>Tester</span>
        </button>
        <button
          type="button"
          className="compact-command primary-soft"
          onClick={onRunOfficialDraw}
          title={
            canRecordOfficialDraw
              ? "Lancer et enregistrer le tirage officiel"
              : "Projet local requis pour enregistrer un tirage officiel"
          }
          aria-label="Lancer un tirage officiel"
          disabled={!canRecordOfficialDraw}
        >
          <Save size={16} />
          <span>Officiel</span>
        </button>
      </div>

      <div className="candidate-list">
        {topCandidates.map((candidate) => (
          <div className="candidate-row" key={candidate.participant.id}>
            <span>{candidate.participant.displayName}</span>
            <meter min={0} max={220} value={candidate.weight} />
            <strong>{candidate.weight}</strong>
          </div>
        ))}
      </div>

      <div className="result-strip">
        <div>
          <span className="metric-label">Dernier tirage</span>
          <strong>{selectedNames.length > 0 ? selectedNames.join(" vs ") : "En attente"}</strong>
          {selectedNames.length > 0 ? (
            <AssetSlotImage slotId="draw.result" alt="" className="feedback-asset" />
          ) : null}
        </div>
        {diceEnabled ? (
          <div>
            <span className="metric-label">Dés</span>
            <strong>{diceAudit ? `${diceAudit.expression} = ${diceAudit.total}` : "Non lancé"}</strong>
          </div>
        ) : null}
        <div>
          <span className="metric-label">Mode</span>
          <strong>{drawAuditMode ? drawModeLabels[drawAuditMode] : "En attente"}</strong>
        </div>
        <div>
          <span className="metric-label">Seed</span>
          <strong>{drawAudit ? drawAudit.seed.slice(-8) : "--------"}</strong>
        </div>
      </div>

      {diceEnabled ? (
        <div className="dice-workbench" aria-label="Lancer de dés">
          <div className="dice-expression-row">
            <label>
              Dés
              <input
                type="text"
                value={diceExpression}
                onChange={(event) => onDiceExpressionChange(event.target.value)}
              />
            </label>
            <button
              type="button"
              className="compact-command"
              onClick={onRollDice}
              title="Lancer l'expression de dés"
              aria-label="Lancer l'expression de dés"
            >
              <Dice5 size={16} />
              <span>Lancer</span>
            </button>
          </div>
          <div className="dice-preset-row" aria-label="Presets de dés">
            {diceExpressionPresets.map((preset) => (
              <button
                type="button"
                className={`dice-preset ${diceExpression === preset ? "selected" : ""}`}
                key={preset}
                onClick={() => onDiceExpressionChange(preset)}
              >
                {preset}
              </button>
            ))}
          </div>
          {diceAudit ? (
            <div className="dice-audit-list">
              {diceAudit.terms.slice(0, 4).map((term, index) => (
                <div className="dice-audit-row" key={`${term.kind}-${index}`}>
                  <strong>{formatDiceTermLabel(term)}</strong>
                  <small>{formatDiceTermDetail(term)}</small>
                </div>
              ))}
            </div>
          ) : null}
        </div>
      ) : null}

      {drawPersistenceNote ? (
        <div className={`draw-note ${drawPersistenceNote.tone}`}>
          <span>{drawPersistenceNote.message}</span>
          {drawPersistenceNote.detail ? (
            <DiagnosticDetailToggle detail={drawPersistenceNote.detail} />
          ) : null}
        </div>
      ) : null}

      {structuredDrawBlocks.length > 0 ? (
        <div className="structured-result-list" aria-label="Résultat du tirage structuré">
          {structuredDrawBlocks.map((block) => (
            <div className="structured-result-row" key={block.id}>
              <span>{block.label}</span>
              <strong>
                {block.selectedNames.length > 0 ? block.selectedNames.join(" vs ") : "Aucun"}
              </strong>
            </div>
          ))}
        </div>
      ) : null}

      <div className="official-draw-history" aria-label="Historique des tirages officiels">
        <div className="history-heading">
          <span className="metric-label">Officiels SQLite</span>
          <strong>{officialDrawHistory.length}</strong>
        </div>
        {officialDrawHistory.length > 0 ? (
          <ol>
            {officialDrawHistory.slice(0, 4).map((item) => (
              <li key={item.snapshotId}>
                <button
                  type="button"
                  className={`official-history-button ${
                    selectedReplayItem?.source === "sqlite" &&
                    selectedReplayItem.snapshotId === item.snapshotId
                      ? "selected"
                      : ""
                  }`}
                  onClick={() => onSelectOfficialDraw(item.snapshotId)}
                >
                  <div>
                    <strong>
                      {item.selectedNames.length > 0 ? item.selectedNames.join(" vs ") : "Audit sans sélection"}
                    </strong>
                    <small>{item.seed ? item.seed.slice(-12) : item.snapshotId.slice(-12)}</small>
                  </div>
                  <time>{new Date(item.createdAt).toLocaleString("fr")}</time>
                </button>
              </li>
            ))}
          </ol>
        ) : (
          <div className="history-empty">Aucun officiel enregistré</div>
        )}
      </div>

      <div className="official-draw-history" aria-label="Exports JSON d'audits officiels">
        <div className="history-heading">
          <span className="metric-label">Exports JSON</span>
          <strong>{localAuditExports.length}</strong>
        </div>
        {localAuditExports.length > 0 ? (
          <ol>
            {localAuditExports.slice(0, 3).map((exportFile) => (
              <li key={exportFile.fileName}>
                <button
                  type="button"
                  className={`official-history-button ${
                    selectedReplayItem?.source === "file" &&
                    selectedReplayItem.fileName === exportFile.fileName
                      ? "selected"
                      : ""
                  }`}
                  onClick={() => onOpenOfficialDrawAuditExport(exportFile.fileName)}
                >
                  <div>
                    <strong>{exportFile.fileName}</strong>
                    <small>{Math.ceil(exportFile.bytes / 1024)} Ko</small>
                  </div>
                  <Eye size={16} aria-hidden="true" />
                </button>
              </li>
            ))}
          </ol>
        ) : (
          <div className="history-empty">Aucun export d'audit</div>
        )}
      </div>

      {selectedReplayItem ? (
        <OfficialDrawReplayPanel
          item={selectedReplayItem}
          exportSummary={drawAuditExportSummary}
          onExportOfficialDrawAudit={onExportOfficialDrawAudit}
        />
      ) : null}
    </article>
  );
}

function formatDiceTermLabel(term: DiceRollAudit["terms"][number]): string {
  const sign = term.sign < 0 ? "-" : "+";

  if (term.kind === "constant") {
    return `${sign}${term.value}`;
  }

  return `${sign}${term.count}d${term.faces}${formatDiceModifiers(term.modifiers)}`;
}

function formatDiceTermDetail(term: DiceRollAudit["terms"][number]): string {
  if (term.kind === "constant") {
    return `Total ${term.subtotal}`;
  }

  if (term.successCount !== undefined) {
    return `Jets ${term.rolls.join(", ")} · ${term.successCount} réussite(s) · total ${term.subtotal}`;
  }

  if (term.droppedRolls.length > 0) {
    return `Gardés ${term.keptRolls.join(", ")} · ignorés ${term.droppedRolls.join(", ")} · total ${term.subtotal}`;
  }

  return `Jets ${term.rolls.join(", ")} · total ${term.subtotal}`;
}

function formatDiceModifiers(modifiers: DiceModifier[]): string {
  return modifiers
    .map((modifier) => {
      if (modifier.kind === "explode") {
        return "!";
      }

      if (modifier.kind === "success") {
        return `${modifier.comparison}${modifier.target}`;
      }

      const tokenByMode = {
        keepHighest: "kh",
        keepLowest: "kl",
        dropHighest: "dh",
        dropLowest: "dl"
      };

      return `${tokenByMode[modifier.mode]}${modifier.count}`;
    })
    .join("");
}

function OfficialDrawReplayPanel({
  item,
  exportSummary,
  onExportOfficialDrawAudit
}: {
  item: OfficialDrawReplayItem;
  exportSummary: ExportOfficialDrawAuditSummary | null;
  onExportOfficialDrawAudit(snapshotId: string): void;
}) {
  const replay = item.replay;
  const matchingExport =
    item.source === "sqlite" && exportSummary?.snapshotId === item.snapshotId
      ? exportSummary
      : null;

  return (
    <div className="official-draw-replay" aria-label="Détail de l'audit officiel">
      <div className="replay-toolbar">
        <div>
          <span className="metric-label">
            {item.source === "file" ? "Audit exporté ouvert" : "Audit sélectionné"}
          </span>
          <strong>{item.selectedNames.length > 0 ? item.selectedNames.join(" vs ") : item.snapshotId}</strong>
          {item.source === "file" && item.fileName ? <small>{item.fileName}</small> : null}
        </div>
        {item.source === "sqlite" ? (
          <button
            type="button"
            className="compact-command"
            onClick={() => onExportOfficialDrawAudit(item.snapshotId)}
            title="Exporter l'audit officiel en JSON"
            aria-label="Exporter l'audit officiel en JSON"
          >
            <Download size={16} />
            <span>Exporter audit</span>
          </button>
        ) : (
          <span className="read-only-badge">Lecture seule</span>
        )}
      </div>

      {matchingExport ? (
        <div className="export-note audit-export-note">
          <Download size={16} aria-hidden="true" />
          <span>{matchingExport.path}</span>
        </div>
      ) : null}

      {item.source === "file" && item.path ? (
        <div className="export-note audit-export-note">
          <Eye size={16} aria-hidden="true" />
          <span>{item.path}</span>
        </div>
      ) : null}

      {replay?.structuredPlan ? (
        <div className="replay-block-list" aria-label="Blocs du tirage structuré">
          {replay.structuredPlan.blocks.map((block) => (
            <div className="replay-block-row" key={block.id}>
              <span>{block.label}</span>
              <strong>
                {block.selectedNames.length > 0 ? block.selectedNames.join(" vs ") : "Aucun"}
              </strong>
            </div>
          ))}
        </div>
      ) : null}

      <div className="replay-summary">
        <div>
          <span className="metric-label">Seed</span>
          <strong>{replay?.seed ?? item.seed ?? item.snapshotId.slice(-12)}</strong>
        </div>
        <div>
          <span className="metric-label">Éligibles</span>
          <strong>{replay ? `${replay.eligibleCount}/${replay.candidateCount}` : "--"}</strong>
        </div>
        <div>
          <span className="metric-label">Poids total</span>
          <strong>{replay ? replay.totalEligibleWeight : "--"}</strong>
        </div>
      </div>

      {replay ? (
        <div className="replay-candidate-list">
          {replay.candidates.slice(0, 8).map((candidate) => (
            <div
              className={`replay-candidate-row ${candidate.selected ? "selected" : ""}`}
              key={candidate.participantId}
            >
              <div className="replay-candidate-main">
                <strong>{candidate.displayName}</strong>
                <small>
                  {candidate.exclusions.length > 0
                    ? candidate.exclusions.map((reason) => reason.message).join(", ")
                    : candidate.weightBreakdown
                        .map((part) => `${part.label} ${part.value}`)
                        .join(" + ")}
                </small>
              </div>
              <div className="replay-candidate-score">
                <span className={`replay-badge ${candidate.selected ? "selected" : ""}`}>
                  {candidate.selected ? "Retenu" : candidate.eligible ? "Éligible" : "Exclu"}
                </span>
                <strong>{candidate.weight}</strong>
              </div>
            </div>
          ))}
        </div>
      ) : (
        <div className="history-empty">Audit détaillé indisponible</div>
      )}
    </div>
  );
}

interface ParticipantPanelProps {
  participants: Participant[];
  localParticipants: LocalParticipantSummary[];
  localProject?: ProjectSummary;
  identityLinkRequests: IdentityLinkRequestSummary[];
  identityPlatform: IdentityPlatform;
  identityDisplayName: string;
  identityStableId: string;
  normalizationSettings: GameNameNormalizationSettings;
  normalizationSeparatorsText: string;
  manualParticipantName: string;
  participantCsvText: string;
  participantCsvPreview: CsvParticipantPreviewSummary | null;
  participantCsvImportSummary: ImportParticipantCsvSummary | null;
  participantDraftNames: Record<string, string>;
  participantMutation: string | null;
  onManualParticipantNameChange(value: string): void;
  onParticipantCsvTextChange(value: string): void;
  onParticipantDraftNameChange(participantId: string, value: string): void;
  onIdentityPlatformChange(value: IdentityPlatform): void;
  onIdentityDisplayNameChange(value: string): void;
  onIdentityStableIdChange(value: string): void;
  onNormalizationSettingsChange(value: GameNameNormalizationSettings): void;
  onNormalizationSeparatorsTextChange(value: string): void;
  onUpdateNormalizationSettings(): void;
  onCreateManualParticipant(): void;
  onPreviewParticipantCsv(): void;
  onImportParticipantCsv(): void;
  onRollbackParticipantCsvImport(): void;
  onRequestIdentityLink(): void;
  onResolveIdentityLinkRequest(requestId: string, decision: "approve" | "reject"): void;
  onUpdateParticipantStatus(
    participantId: string,
    status: LocalParticipantSummary["status"]
  ): void;
  onRenameParticipant(participantId: string): void;
  onDeleteOrArchiveParticipant(participantId: string): void;
  // UX-R10
  projectSeasons: SeasonSummary[];
  activeBanEvents: BanEventSummary[];
  banMutation: string | null;
  onBanParticipant(participantId: string, scope: BanScope, seasonId: string | null): void;
  onLiftParticipantBan(banEventId: string): void;
  // One-click status controls (join / suspend), requested after launch.
  onJoinParticipant(participantId: string): void;
  onSuspendParticipant(participantId: string, penaltyPoints: number): void;
}

function ParticipantPanel({
  participants,
  localParticipants,
  localProject,
  identityLinkRequests,
  identityPlatform,
  identityDisplayName,
  identityStableId,
  normalizationSettings,
  normalizationSeparatorsText,
  manualParticipantName,
  participantCsvText,
  participantCsvPreview,
  participantCsvImportSummary,
  participantDraftNames,
  participantMutation,
  onManualParticipantNameChange,
  onParticipantCsvTextChange,
  onParticipantDraftNameChange,
  onIdentityPlatformChange,
  onIdentityDisplayNameChange,
  onIdentityStableIdChange,
  onNormalizationSettingsChange,
  onNormalizationSeparatorsTextChange,
  onUpdateNormalizationSettings,
  onCreateManualParticipant,
  onPreviewParticipantCsv,
  onImportParticipantCsv,
  onRollbackParticipantCsvImport,
  onRequestIdentityLink,
  onResolveIdentityLinkRequest,
  onUpdateParticipantStatus,
  onRenameParticipant,
  onDeleteOrArchiveParticipant,
  projectSeasons,
  activeBanEvents,
  banMutation,
  onBanParticipant,
  onLiftParticipantBan,
  onJoinParticipant,
  onSuspendParticipant
}: ParticipantPanelProps) {
  const [banScopeSeasonId, setBanScopeSeasonId] = useState<string>(projectSeasons[0]?.id ?? "");
  const rows =
    localParticipants.length > 0
      ? localParticipants.map((participant) => ({
          id: participant.id,
          displayName: participant.displayName,
          platform: participant.identityCount > 0 ? `${participant.identityCount} identité` : "manual",
          status: participant.status,
          penaltyPoints: participant.penaltyPoints,
          local: true
        }))
      : participants.map((participant) => ({
          id: participant.id,
          displayName: participant.displayName,
          platform: participant.identities[0]?.platform ?? "manual",
          status: participant.status,
          penaltyPoints: 0,
          local: false
        }));

  return (
    <article className="panel table-panel" id="participants">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Participants</p>
          <h2>Identités</h2>
        </div>
        <Users size={22} aria-hidden="true" />
      </div>
      <form
        className="participant-form"
        onSubmit={(event) => {
          event.preventDefault();
          onCreateManualParticipant();
        }}
      >
        <label>
          PseudoInGame
          <input
            type="text"
            value={manualParticipantName}
            onChange={(event) => onManualParticipantNameChange(event.target.value)}
            disabled={!localProject}
            autoComplete="off"
          />
        </label>
        <button
          type="submit"
          className="compact-command"
          disabled={!localProject || manualParticipantName.trim().length === 0}
        >
          <UserPlus size={16} />
          Ajouter
        </button>
      </form>
      <div className="normalization-box">
        <label>
          Unicode
          <select
            value={normalizationSettings.unicode}
            onChange={(event) =>
              onNormalizationSettingsChange({
                ...normalizationSettings,
                unicode: event.target.value as GameNameNormalizationSettings["unicode"]
              })
            }
            disabled={!localProject}
          >
            {(["NFKC", "NFC", "NFD", "NFKD", "none"] as GameNameNormalizationSettings["unicode"][]).map(
              (unicode) => (
                <option key={unicode} value={unicode}>
                  {unicode}
                </option>
              )
            )}
          </select>
        </label>
        <label>
          Séparateurs ignorés
          <input
            type="text"
            value={normalizationSeparatorsText}
            onChange={(event) => onNormalizationSeparatorsTextChange(event.target.value)}
            disabled={!localProject}
            placeholder="-, _, ."
            autoComplete="off"
          />
        </label>
        <label className="toggle-row compact">
          <input
            type="checkbox"
            checked={normalizationSettings.caseSensitive}
            onChange={(event) =>
              onNormalizationSettingsChange({
                ...normalizationSettings,
                caseSensitive: event.target.checked
              })
            }
            disabled={!localProject}
          />
          Casse sensible
        </label>
        <label className="toggle-row compact">
          <input
            type="checkbox"
            checked={normalizationSettings.trimWhitespace}
            onChange={(event) =>
              onNormalizationSettingsChange({
                ...normalizationSettings,
                trimWhitespace: event.target.checked
              })
            }
            disabled={!localProject}
          />
          Trim
        </label>
        <button
          type="button"
          className="compact-command"
          disabled={!localProject}
          onClick={onUpdateNormalizationSettings}
        >
          <Save size={16} />
          Normaliser
        </button>
      </div>
      <div className="csv-import-box">
        <label>
          CSV participants
          <textarea
            value={participantCsvText}
            onChange={(event) => onParticipantCsvTextChange(event.target.value)}
            disabled={!localProject}
            placeholder={"PseudoInGame\nSolaria\nDragon Prime"}
            rows={4}
          />
        </label>
        <div className="csv-actions">
          <button
            type="button"
            className="compact-command"
            disabled={!localProject || participantCsvText.trim().length === 0}
            onClick={onPreviewParticipantCsv}
          >
            <Eye size={16} />
            Aperçu
          </button>
          <button
            type="button"
            className="compact-command primary-soft"
            disabled={
              !localProject ||
              participantCsvText.trim().length === 0 ||
              participantCsvPreview?.creatableCount === 0 ||
              participantCsvImportSummary?.status === "imported"
            }
            onClick={onImportParticipantCsv}
          >
            <Upload size={16} />
            Importer
          </button>
          {participantCsvImportSummary?.status === "imported" &&
          participantCsvImportSummary.importBatchId ? (
            <button
              type="button"
              className="compact-command danger-soft"
              onClick={onRollbackParticipantCsvImport}
            >
              <Undo2 size={16} />
              Annuler
            </button>
          ) : null}
        </div>
        {participantCsvPreview ? (
          <>
            <div className="csv-summary" aria-label="Résumé CSV">
              <span>{participantCsvPreview.creatableCount} créable(s)</span>
              <span>{participantCsvPreview.duplicateCount} doublon(s)</span>
              <span>{participantCsvPreview.invalidCount} invalide(s)</span>
              {participantCsvImportSummary ? (
                <span>{participantCsvImportSummary.createdCount} créé(s)</span>
              ) : null}
            </div>
            <ul className="csv-preview-list">
              {participantCsvPreview.rows.slice(0, 8).map((row) => (
                <li key={`${row.rowNumber}-${row.displayName}`}>
                  <span>#{row.rowNumber}</span>
                  <strong>{row.displayName || "Sans pseudo"}</strong>
                  <em className={`csv-row-status ${row.status}`}>
                    {csvParticipantStatusLabels[row.status]}
                  </em>
                  <small>
                    {row.existingParticipant?.displayName ?? row.reason ?? row.normalizedGameName ?? ""}
                  </small>
                </li>
              ))}
            </ul>
          </>
        ) : null}
      </div>
      <form
        className="identity-review-box"
        onSubmit={(event) => {
          event.preventDefault();
          onRequestIdentityLink();
        }}
      >
        <label>
          Plateforme
          <select
            value={identityPlatform}
            onChange={(event) => onIdentityPlatformChange(event.target.value as IdentityPlatform)}
            disabled={!localProject}
          >
            {(["twitch", "youtube"] as IdentityPlatform[]).map((platform) => (
              <option key={platform} value={platform}>
                {identityPlatformLabels[platform]}
              </option>
            ))}
          </select>
        </label>
        <label>
          Pseudo
          <input
            type="text"
            value={identityDisplayName}
            onChange={(event) => onIdentityDisplayNameChange(event.target.value)}
            disabled={!localProject}
            autoComplete="off"
          />
        </label>
        <label>
          ID stable
          <input
            type="text"
            value={identityStableId}
            onChange={(event) => onIdentityStableIdChange(event.target.value)}
            disabled={!localProject}
            autoComplete="off"
          />
        </label>
        <button
          type="submit"
          className="compact-command"
          disabled={!localProject || !identityDisplayName.trim() || !identityStableId.trim()}
        >
          <Link2 size={16} />
          Tester
        </button>
      </form>
      {identityLinkRequests.length > 0 ? (
        <ul className="identity-request-list">
          {identityLinkRequests.map((request) => (
            <li key={request.id}>
              <div>
                <strong>{request.displayName}</strong>
                <small>
                  {identityPlatformLabels[request.platform]} → {request.participantDisplayName}
                </small>
              </div>
              <div className="identity-request-actions">
                <button
                  type="button"
                  className="icon-only-command approve"
                  onClick={() => onResolveIdentityLinkRequest(request.id, "approve")}
                  title={`Valider ${request.displayName}`}
                  aria-label={`Valider ${request.displayName}`}
                >
                  <CheckCircle2 size={16} />
                </button>
                <button
                  type="button"
                  className="icon-only-command danger"
                  onClick={() => onResolveIdentityLinkRequest(request.id, "reject")}
                  title={`Rejeter ${request.displayName}`}
                  aria-label={`Rejeter ${request.displayName}`}
                >
                  <XCircle size={16} />
                </button>
              </div>
            </li>
          ))}
        </ul>
      ) : null}
      {participantMutation ? <div className="participant-note">{participantMutation}</div> : null}
      {banMutation ? <div className="participant-note">{banMutation}</div> : null}
      <div className="table-wrap">
        <table>
          <thead>
            <tr>
              <th>Pseudo</th>
              <th>Plateforme</th>
              <th>État</th>
              <th>Renommer</th>
              <th>Action</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((participant) => (
              <tr key={participant.id}>
                <td>{participant.displayName}</td>
                <td>{participant.platform}</td>
                <td>
                  <StatusBadge status={participant.status} />
                  {participant.penaltyPoints < 0 ? (
                    <small className="participant-penalty-note">
                      {participant.penaltyPoints} pt
                    </small>
                  ) : null}
                </td>
                <td>
                  {participant.local ? (
                    <div className="rename-cell">
                      <input
                        type="text"
                        value={participantDraftNames[participant.id] ?? participant.displayName}
                        onChange={(event) =>
                          onParticipantDraftNameChange(participant.id, event.target.value)
                        }
                      />
                      <button
                        type="button"
                        className="icon-only-command"
                        onClick={() => onRenameParticipant(participant.id)}
                        disabled={
                          (participantDraftNames[participant.id] ?? participant.displayName).trim()
                            .length === 0
                        }
                        title={`Renommer ${participant.displayName}`}
                        aria-label={`Renommer ${participant.displayName}`}
                      >
                        <Save size={16} />
                      </button>
                    </div>
                  ) : (
                    <span className="read-only-cell">Démo</span>
                  )}
                </td>
                <td>
                  {participant.local ? (
                    <div className="participant-actions">
                      <div
                        className="participant-status-actions"
                        role="group"
                        aria-label={`Changer l'état de ${participant.displayName}`}
                      >
                        <button
                          type="button"
                          className="icon-only-command"
                          onClick={() => onJoinParticipant(participant.id)}
                          title={`${participant.displayName} rejoint la file`}
                          aria-label={`${participant.displayName} rejoint la file`}
                        >
                          <LogIn size={16} />
                        </button>
                        <button
                          type="button"
                          className={`icon-only-command ${participant.status === "active" ? "approve" : ""}`}
                          onClick={() => onUpdateParticipantStatus(participant.id, "active")}
                          title={`Marquer ${participant.displayName} actif`}
                          aria-label={`Marquer ${participant.displayName} actif`}
                        >
                          <CheckCircle2 size={16} />
                        </button>
                        <button
                          type="button"
                          className={`icon-only-command ${participant.status === "suspended" ? "neutral" : ""}`}
                          onClick={() => onSuspendParticipant(participant.id, 0)}
                          title={`Suspendre ${participant.displayName} pour ce tour`}
                          aria-label={`Suspendre ${participant.displayName} pour ce tour`}
                        >
                          <Pause size={16} />
                        </button>
                        <button
                          type="button"
                          className={`icon-only-command ${participant.status === "suspended" ? "neutral" : ""}`}
                          onClick={() => onSuspendParticipant(participant.id, -1)}
                          title={`Suspendre ${participant.displayName} pour ce tour avec pénalité (-1 point)`}
                          aria-label={`Suspendre ${participant.displayName} pour ce tour avec pénalité (-1 point)`}
                        >
                          <MinusCircle size={16} />
                        </button>
                        <button
                          type="button"
                          className={`icon-only-command danger ${participant.status === "banned" ? "danger" : ""}`}
                          onClick={() => onBanParticipant(participant.id, "project", null)}
                          title={`Bannir ${participant.displayName}`}
                          aria-label={`Bannir ${participant.displayName}`}
                        >
                          <ShieldOff size={16} />
                        </button>
                      </div>
                      <button
                        type="button"
                        className="icon-only-command danger"
                        onClick={() => onDeleteOrArchiveParticipant(participant.id)}
                        title={`Retirer ${participant.displayName}`}
                        aria-label={`Retirer ${participant.displayName}`}
                      >
                        <Trash2 size={16} />
                      </button>
                      {projectSeasons.length > 0 ? (
                        <div className="participant-ban-scope">
                          <select
                            aria-label={`Saison à bannir pour ${participant.displayName}`}
                            value={banScopeSeasonId}
                            onChange={(event) => setBanScopeSeasonId(event.target.value)}
                          >
                            {projectSeasons.map((season) => (
                              <option key={season.id} value={season.id}>
                                {season.name}
                              </option>
                            ))}
                          </select>
                          <button
                            type="button"
                            className="icon-only-command danger"
                            onClick={() =>
                              onBanParticipant(participant.id, "season", banScopeSeasonId)
                            }
                            title={`Bannir ${participant.displayName} pour cette saison`}
                            aria-label={`Bannir ${participant.displayName} pour cette saison`}
                          >
                            <ShieldOff size={16} />
                          </button>
                        </div>
                      ) : null}
                      {activeBanEvents
                        .filter((event) => event.participantId === participant.id)
                        .map((event) => (
                          <div className="participant-ban-badge" key={event.id}>
                            <span>
                              {event.scope === "project"
                                ? "Banni · projet"
                                : `Banni · ${projectSeasons.find((season) => season.id === event.seasonId)?.name ?? "saison"}`}
                            </span>
                            <button
                              type="button"
                              className="link-button"
                              onClick={() => onLiftParticipantBan(event.id)}
                            >
                              Lever
                            </button>
                          </div>
                        ))}
                    </div>
                  ) : (
                    <span className="read-only-cell">Démo</span>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </article>
  );
}

function StatusBadge({ status }: { status: Participant["status"] }) {
  return (
    <span className={`status-badge ${status}`}>
      {status === "active" ? <CheckCircle2 size={14} /> : <AlertTriangle size={14} />}
      {status}
    </span>
  );
}

function matchStatusLabel(match: MatchSummary): string {
  if (match.status === "pending") {
    return "À saisir";
  }

  if (match.resultType === "voided" || match.status === "voided") {
    return "Annulé";
  }

  if (match.resultType === "draw") {
    return "Nul";
  }

  if (match.resultType === "forfeit") {
    return `Forfait ${match.forfeitParticipantDisplayName ?? ""}`.trim();
  }

  return match.winnerDisplayName ? `Victoire ${match.winnerDisplayName}` : "Résultat";
}

function matchResultMutationMessage(match: MatchSummary): string {
  if (match.status === "pending") {
    return "Résultat remis en attente";
  }

  if (match.resultType === "voided" || match.status === "voided") {
    return "Match annulé";
  }

  if (match.resultType === "draw") {
    return "Match nul enregistré";
  }

  if (match.resultType === "forfeit") {
    return match.forfeitParticipantDisplayName
      ? `Forfait ${match.forfeitParticipantDisplayName} enregistré`
      : "Forfait enregistré";
  }

  return match.winnerDisplayName
    ? `Victoire ${match.winnerDisplayName} enregistrée`
    : "Résultat enregistré";
}

function chatEventTypeForCommand(kind: ChatCommandKind): DomainEvent["type"] | null {
  if (kind === "register") {
    return "participant.registered";
  }

  if (kind === "join") {
    return "participation.joined";
  }

  if (kind === "leave") {
    return "participation.left";
  }

  return null;
}

function chatCommandMutationMessage(command: ParsedChatCommand): string {
  if (command.kind === "register") {
    return `${command.gameName ?? command.displayName} détecté pour inscription`;
  }

  if (command.kind === "join") {
    return `${command.displayName} rejoint la file`;
  }

  if (command.kind === "leave") {
    return `${command.displayName} quitte la file`;
  }

  return command.command ? `Commande ${command.command} ignorée` : "Message sans commande ignoré";
}

function chatCommandApplyMutationMessage(summary: ApplyChatCommandSummary): string {
  const participantName = summary.participant?.displayName ?? summary.request?.displayName ?? "Viewer";

  if (summary.status === "registered") {
    return `${participantName} inscrit depuis le chat`;
  }

  if (summary.status === "alreadyRegistered") {
    return `${participantName} déjà inscrit`;
  }

  if (summary.status === "pendingReview") {
    return `${participantName} attend validation d'identité`;
  }

  if (summary.status === "joined") {
    return `${participantName} ajouté à la file SQLite`;
  }

  if (summary.status === "alreadyQueued") {
    return `${participantName} est déjà dans la file`;
  }

  if (summary.status === "left") {
    return `${participantName} retiré de la file`;
  }

  if (summary.status === "notQueued") {
    return `${participantName} n'a pas d'entrée active`;
  }

  if (summary.status === "notRegistered") {
    return "Identité chat inconnue pour cette sortie de file";
  }

  return `${participantName} ne peut pas rejoindre la file`;
}

function chatCommandDetail(command: ParsedChatCommand): string {
  const identity = `${chatPlatformLabels[command.platform]} · ${command.stablePlatformId}`;

  if (command.kind === "register") {
    return `${identity} · ${command.gameName ?? "pseudo manquant"}`;
  }

  return `${identity} · ${command.rawText}`;
}

interface MatchPanelProps {
  matches: MatchSummary[];
  localProject?: ProjectSummary;
  matchMutation: string | null;
  eligibleParticipants: LocalParticipantSummary[];
  onRecordMatchResult(
    matchId: string,
    resultType: MatchResultType,
    winnerId?: string | null,
    forfeitParticipantId?: string | null
  ): void;
  onUndoMatchResult(matchId: string): void;
  onReplaceMatchParticipant(
    matchId: string,
    absentParticipantId: string,
    replacementParticipantId: string
  ): void;
}

function MatchPanel({
  matches,
  localProject,
  matchMutation,
  eligibleParticipants,
  onRecordMatchResult,
  onUndoMatchResult,
  onReplaceMatchParticipant
}: MatchPanelProps) {
  return (
    <article className="panel match-panel" id="matches">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Résultats</p>
          <h2>Matchs</h2>
        </div>
        <ClipboardList size={22} aria-hidden="true" />
      </div>

      {matchMutation ? <div className="match-note">{matchMutation}</div> : null}

      {localProject && matches.length > 0 ? (
        <ul className="match-list">
          {matches.slice(0, 6).map((match) => (
            <li key={match.id}>
              <div className="match-main">
                <div className="match-versus">
                  <strong>{match.participantADisplayName}</strong>
                  {match.resultType === "win" ? (
                    <AssetSlotImage
                      slotId={match.winnerId === match.participantAId ? "leaderboard.win" : "leaderboard.loss"}
                      alt=""
                      className="feedback-asset"
                    />
                  ) : null}
                  <span>vs</span>
                  <strong>{match.participantBDisplayName}</strong>
                  {match.resultType === "win" ? (
                    <AssetSlotImage
                      slotId={match.winnerId === match.participantBId ? "leaderboard.win" : "leaderboard.loss"}
                      alt=""
                      className="feedback-asset"
                    />
                  ) : null}
                </div>
                <span className={`match-status ${match.status} ${match.resultType}`}>
                  {matchStatusLabel(match)}
                </span>
              </div>
              <div className="match-actions">
                <button
                  className={`icon-only-command ${
                    match.resultType === "win" && match.winnerId === match.participantAId
                      ? "approve"
                      : ""
                  }`}
                  type="button"
                  title={`Victoire ${match.participantADisplayName}`}
                  aria-label={`Victoire ${match.participantADisplayName}`}
                  onClick={() => onRecordMatchResult(match.id, "win", match.participantAId)}
                >
                  <CheckCircle2 size={16} />
                </button>
                <button
                  className={`icon-only-command ${
                    match.resultType === "win" && match.winnerId === match.participantBId
                      ? "approve"
                      : ""
                  }`}
                  type="button"
                  title={`Victoire ${match.participantBDisplayName}`}
                  aria-label={`Victoire ${match.participantBDisplayName}`}
                  onClick={() => onRecordMatchResult(match.id, "win", match.participantBId)}
                >
                  <CheckCircle2 size={16} />
                </button>
                <button
                  className={`icon-only-command ${match.resultType === "draw" ? "neutral" : ""}`}
                  type="button"
                  title="Match nul"
                  aria-label="Match nul"
                  onClick={() => onRecordMatchResult(match.id, "draw")}
                >
                  <GitBranch size={16} />
                </button>
                <button
                  className={`icon-only-command ${
                    match.resultType === "forfeit" &&
                    match.forfeitParticipantId === match.participantAId
                      ? "danger"
                      : ""
                  }`}
                  type="button"
                  title={`Forfait ${match.participantADisplayName}`}
                  aria-label={`Forfait ${match.participantADisplayName}`}
                  onClick={() =>
                    onRecordMatchResult(
                      match.id,
                      "forfeit",
                      match.participantBId,
                      match.participantAId
                    )
                  }
                >
                  <XCircle size={16} />
                </button>
                <button
                  className={`icon-only-command ${
                    match.resultType === "forfeit" &&
                    match.forfeitParticipantId === match.participantBId
                      ? "danger"
                      : ""
                  }`}
                  type="button"
                  title={`Forfait ${match.participantBDisplayName}`}
                  aria-label={`Forfait ${match.participantBDisplayName}`}
                  onClick={() =>
                    onRecordMatchResult(
                      match.id,
                      "forfeit",
                      match.participantAId,
                      match.participantBId
                    )
                  }
                >
                  <XCircle size={16} />
                </button>
                <button
                  className={`icon-only-command ${match.resultType === "voided" ? "danger" : ""}`}
                  type="button"
                  title="Annuler le match"
                  aria-label="Annuler le match"
                  onClick={() => onRecordMatchResult(match.id, "voided")}
                >
                  <AlertTriangle size={16} />
                </button>
                <button
                  className="icon-only-command"
                  type="button"
                  title="Annuler la dernière correction"
                  aria-label="Annuler la dernière correction"
                  onClick={() => onUndoMatchResult(match.id)}
                >
                  <Undo2 size={16} />
                </button>
                <button
                  className="icon-only-command"
                  type="button"
                  title="Remettre en attente"
                  aria-label="Remettre en attente"
                  disabled={match.status === "pending"}
                  onClick={() => onRecordMatchResult(match.id, "pending")}
                >
                  <RefreshCw size={16} />
                </button>
              </div>
              {match.status === "pending" ? (
                <MatchNoShowControl
                  match={match}
                  eligibleParticipants={eligibleParticipants}
                  onReplace={onReplaceMatchParticipant}
                />
              ) : null}
            </li>
          ))}
        </ul>
      ) : (
        <div className="match-empty">
          {localProject ? "Aucun match local" : "Initialise le projet local pour saisir les résultats"}
        </div>
      )}
    </article>
  );
}

interface MatchNoShowControlProps {
  match: MatchSummary;
  eligibleParticipants: LocalParticipantSummary[];
  onReplace(matchId: string, absentParticipantId: string, replacementParticipantId: string): void;
}

// UX-R13: replaces a no-show in a pending match without touching the other
// participant or re-running the draw -- storage::replace_match_participant
// does the actual validation, this just picks who's absent and who's in.
function MatchNoShowControl({ match, eligibleParticipants, onReplace }: MatchNoShowControlProps) {
  const [absentParticipantId, setAbsentParticipantId] = useState(match.participantAId);
  const replacements = eligibleParticipants.filter(
    (participant) =>
      participant.status === "active" &&
      participant.id !== match.participantAId &&
      participant.id !== match.participantBId
  );
  const [replacementParticipantId, setReplacementParticipantId] = useState(replacements[0]?.id ?? "");

  if (replacements.length === 0) {
    return null;
  }

  const currentReplacement = replacements.some(
    (participant) => participant.id === replacementParticipantId
  )
    ? replacementParticipantId
    : replacements[0].id;

  return (
    <div
      className="match-no-show"
      aria-label={`Remplacer un participant absent - ${match.participantADisplayName} vs ${match.participantBDisplayName}`}
    >
      <label>
        Absent
        <select
          value={absentParticipantId}
          onChange={(event) => setAbsentParticipantId(event.target.value)}
        >
          <option value={match.participantAId}>{match.participantADisplayName}</option>
          <option value={match.participantBId}>{match.participantBDisplayName}</option>
        </select>
      </label>
      <label>
        Remplaçant
        <select
          value={currentReplacement}
          onChange={(event) => setReplacementParticipantId(event.target.value)}
        >
          {replacements.map((participant) => (
            <option key={participant.id} value={participant.id}>
              {participant.displayName}
            </option>
          ))}
        </select>
      </label>
      <button
        type="button"
        className="compact-command"
        onClick={() => onReplace(match.id, absentParticipantId, currentReplacement)}
        title="Remplacer le participant absent"
        aria-label="Remplacer le participant absent"
      >
        <UserCog size={16} />
        Remplacer
      </button>
    </div>
  );
}

interface DuelWorkflowPanelProps {
  projectId: string | null;
}

type DuelWorkflowLoadState =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "loaded" }
  | { status: "error"; message: string };

const duelDrawBaseConfig: Omit<DrawConfig, "selectedCount" | "queueParticipantIds"> = {
  requireJoin: true,
  cooldownRounds: 0,
  preventImmediateRepeat: true,
  baseWeight: 1,
  neverSelectedBonus: 0,
  waitingRoundBonus: 0,
  maxWaitingBonus: 0
};

function toDuelRules(rules: DuelRuleSummary[]): DuelRule[] {
  return rules.map((rule) => ({ id: rule.id, name: rule.name, description: rule.description }));
}

// Requested after launch: a Yu-Gi-Oh-style format where exactly one duel
// is ever in progress -- draw a rule, draw 2 players from the chat
// !join queue (each independently re-rollable), play, then either
// declare a winner (recorded as a real match result, feeding the
// leaderboard as usual) or "Duel abandonné" (recorded as a voided match,
// which src/domain/leaderboard.ts already excludes entirely). Only the
// interface for the current phase is shown -- see
// src/domain/duelWorkflow.ts for the underlying state machine and
// docs/ux-corrective-roadmap.md for the full design writeup.
export function DuelWorkflowPanel({ projectId }: DuelWorkflowPanelProps) {
  const [loadState, setLoadState] = useState<DuelWorkflowLoadState>({ status: "idle" });
  const [participants, setParticipants] = useState<LocalParticipantSummary[]>([]);
  const [queueEntries, setQueueEntries] = useState<LocalQueueEntrySummary[]>([]);
  const [rules, setRules] = useState<DuelRuleSummary[]>([]);
  const [workflow, setWorkflow] = useState<DuelWorkflowState>(initialDuelWorkflowState);
  const [manualRuleId, setManualRuleId] = useState("");
  const [draftPlayerAId, setDraftPlayerAId] = useState<string | null>(null);
  const [draftPlayerBId, setDraftPlayerBId] = useState<string | null>(null);
  const [currentMatchId, setCurrentMatchId] = useState<string | null>(null);
  const [historyRound, setHistoryRound] = useState(0);
  const [history, setHistory] = useState<ParticipationHistoryEntry[]>([]);
  const [note, setNote] = useState<string | null>(null);
  const [showParticipants, setShowParticipants] = useState(false);

  const refresh = useCallback(async () => {
    if (!projectId) {
      return;
    }

    setLoadState({ status: "loading" });

    try {
      const [nextParticipants, nextQueueEntries, nextRules] = await Promise.all([
        listProjectParticipants(projectId),
        listProjectQueueEntries(projectId),
        listProjectDuelRules(projectId)
      ]);
      setParticipants(nextParticipants);
      setQueueEntries(nextQueueEntries);
      setRules(nextRules);
      setLoadState({ status: "loaded" });
    } catch (error) {
      setLoadState({
        status: "error",
        message: error instanceof Error ? error.message : String(error)
      });
    }
  }, [projectId]);

  useEffect(() => {
    if (!isTauriRuntime() || !projectId) {
      return;
    }

    void refresh();
  }, [projectId, refresh]);

  const domainParticipants = useMemo<Participant[]>(
    () =>
      participants.map((participant) => ({
        id: participant.id,
        displayName: participant.displayName,
        normalizedGameName: participant.normalizedGameName,
        status: participant.status,
        identities: [],
        createdAt: participant.createdAt,
        updatedAt: participant.updatedAt
      })),
    [participants]
  );
  const queueParticipantIds = useMemo(
    () =>
      queueEntries.filter((entry) => entry.state === "active").map((entry) => entry.participantId),
    [queueEntries]
  );
  const phase = deriveDuelPhase(workflow);
  const currentRule = rules.find((rule) => rule.id === workflow.currentRuleId) ?? null;
  const nextRule = rules.find((rule) => rule.id === workflow.nextRuleId) ?? null;

  function participantName(id: string | null): string {
    return participants.find((participant) => participant.id === id)?.displayName ?? "?";
  }

  function drawParticipants(count: number, excludeIds: string[]): string[] | null {
    const config: DrawConfig = { ...duelDrawBaseConfig, selectedCount: count, queueParticipantIds };
    const pool = domainParticipants.filter((participant) => !excludeIds.includes(participant.id));
    const preview = previewDraw(pool, config, history);
    const run = runWeightedDraw(
      preview,
      config,
      createSeededRandom(createEntropySeed("duel-draw"))
    );

    if (run.status !== "completed" || run.selectedParticipantIds.length < count) {
      return null;
    }

    return run.selectedParticipantIds;
  }

  function handleDrawRule() {
    const picked = pickRandomRule(toDuelRules(rules), createSeededRandom(createEntropySeed("duel-rule")));

    if (!picked) {
      setNote("Aucune règle dans le catalogue -- ajoutez-en une en Administration.");
      return;
    }

    setWorkflow((current) => confirmDuelRule(current, picked.id));
    setNote(`Règle tirée : ${picked.name}`);
  }

  function handleConfirmManualRule() {
    if (!manualRuleId) {
      return;
    }

    const rule = rules.find((candidate) => candidate.id === manualRuleId);
    setWorkflow((current) => confirmDuelRule(current, manualRuleId));
    setNote(rule ? `Règle choisie : ${rule.name}` : null);
  }

  function handleDrawPlayers() {
    const drawn = drawParticipants(2, []);

    if (!drawn) {
      setNote("Tirage impossible -- pas assez de participants ayant rejoint la file.");
      return;
    }

    setDraftPlayerAId(drawn[0]);
    setDraftPlayerBId(drawn[1]);
  }

  function handleRerollSlot(slot: "a" | "b") {
    const otherId = slot === "a" ? draftPlayerBId : draftPlayerAId;
    const redrawn = drawParticipants(1, otherId ? [otherId] : []);

    if (!redrawn) {
      setNote("Relance impossible -- plus personne d'éligible.");
      return;
    }

    if (slot === "a") {
      setDraftPlayerAId(redrawn[0]);
    } else {
      setDraftPlayerBId(redrawn[0]);
    }
  }

  async function handleConfirmPlayers() {
    if (!projectId || !draftPlayerAId || !draftPlayerBId) {
      return;
    }

    try {
      const match = await createMatch(projectId, draftPlayerAId, draftPlayerBId);

      if (!match) {
        setNote("Indisponible en prévisualisation web.");
        return;
      }

      await liftAllActiveSuspensions(projectId);

      const nextRound = historyRound + 1;
      setHistory((current) => [
        ...current,
        { participantId: draftPlayerAId, roundId: match.id, roundIndex: nextRound },
        { participantId: draftPlayerBId, roundId: match.id, roundIndex: nextRound }
      ]);
      setHistoryRound(nextRound);
      setCurrentMatchId(match.id);
      setWorkflow((current) => confirmDuelPlayers(current, draftPlayerAId, draftPlayerBId));
      setNote(`Duel : ${participantName(draftPlayerAId)} vs ${participantName(draftPlayerBId)}`);
      setDraftPlayerAId(null);
      setDraftPlayerBId(null);
      await refresh();
    } catch (error) {
      setNote(error instanceof Error ? error.message : String(error));
    }
  }

  function handleDrawNextRule() {
    const picked = pickRandomRule(
      toDuelRules(rules),
      createSeededRandom(createEntropySeed("duel-next-rule"))
    );

    if (!picked) {
      setNote("Aucune règle dans le catalogue.");
      return;
    }

    setWorkflow((current) => setNextDuelRule(current, picked.id));
    setNote(`Règle pré-tirée pour le prochain duel : ${picked.name}`);
  }

  function handleConfirmManualNextRule() {
    if (!manualRuleId) {
      return;
    }

    const rule = rules.find((candidate) => candidate.id === manualRuleId);
    setWorkflow((current) => setNextDuelRule(current, manualRuleId));
    setNote(rule ? `Prochaine règle choisie : ${rule.name}` : null);
  }

  async function handleDeclareWinner(winnerId: string) {
    if (!projectId || !currentMatchId) {
      return;
    }

    try {
      const result = await recordMatchResult(projectId, currentMatchId, {
        resultType: "win",
        winnerId
      });

      if (!result) {
        setNote("Indisponible en prévisualisation web.");
        return;
      }

      setWorkflow((current) => completeDuelWithWinner(current));
      setCurrentMatchId(null);
      setNote(`Victoire ${participantName(winnerId)} enregistrée`);
    } catch (error) {
      setNote(error instanceof Error ? error.message : String(error));
    }
  }

  async function handleAbandonDuel() {
    if (!projectId || !currentMatchId) {
      return;
    }

    try {
      const result = await recordMatchResult(projectId, currentMatchId, { resultType: "voided" });

      if (!result) {
        setNote("Indisponible en prévisualisation web.");
        return;
      }

      setWorkflow((current) => abandonDuel(current));
      setCurrentMatchId(null);
      setNote("Duel abandonné -- aucun impact sur les scores");
    } catch (error) {
      setNote(error instanceof Error ? error.message : String(error));
    }
  }

  async function handleOverlayJoin(participantId: string) {
    if (!projectId) {
      return;
    }
    await joinParticipantToQueue(projectId, participantId);
    await refresh();
  }

  async function handleOverlayActive(participantId: string) {
    if (!projectId) {
      return;
    }
    await updateParticipantStatus(projectId, participantId, "active");
    await refresh();
  }

  async function handleOverlaySuspend(participantId: string, penaltyPoints: number) {
    if (!projectId) {
      return;
    }
    await suspendParticipant(projectId, participantId, penaltyPoints);
    await refresh();
  }

  async function handleOverlayBan(participantId: string) {
    if (!projectId) {
      return;
    }
    await banParticipant(projectId, participantId, "project", null, null);
    await refresh();
  }

  return (
    <article className="panel duel-workflow-panel" id="duel">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Duel</p>
          <h2>Tirage de duel</h2>
        </div>
        {isTauriRuntime() && projectId ? (
          <button
            type="button"
            className="compact-command"
            onClick={() => setShowParticipants((current) => !current)}
          >
            <Users size={16} />
            {showParticipants ? "Retour au tirage" : "Voir les participants"}
          </button>
        ) : null}
      </div>

      {!isTauriRuntime() ? (
        <p className="credentials-note">
          Indisponible en prévisualisation web — ouvrez l&apos;application de bureau pour le
          tirage de duel.
        </p>
      ) : null}
      {isTauriRuntime() && !projectId ? (
        <p className="credentials-note">Aucun projet actif.</p>
      ) : null}
      {loadState.status === "error" ? (
        <small className="credential-test-error">{loadState.message}</small>
      ) : null}

      {isTauriRuntime() && projectId && showParticipants ? (
        <div className="duel-participant-overlay" aria-label="Participants (aperçu duel)">
          {participants.length === 0 ? (
            <div className="empty-local-project">
              <span>Aucun participant</span>
            </div>
          ) : (
            participants.map((participant) => (
              <div className="local-project-row" key={participant.id}>
                <div>
                  <strong>{participant.displayName}</strong>
                  <small>
                    {participantStatusLabels[participant.status]}
                    {queueParticipantIds.includes(participant.id) ? " · en file" : ""}
                  </small>
                </div>
                <div className="participant-status-actions">
                  <button
                    type="button"
                    className="icon-only-command"
                    onClick={() => void handleOverlayJoin(participant.id)}
                    title={`${participant.displayName} rejoint la file`}
                    aria-label={`${participant.displayName} rejoint la file`}
                  >
                    <LogIn size={16} />
                  </button>
                  <button
                    type="button"
                    className="icon-only-command"
                    onClick={() => void handleOverlayActive(participant.id)}
                    title={`Marquer ${participant.displayName} actif`}
                    aria-label={`Marquer ${participant.displayName} actif`}
                  >
                    <CheckCircle2 size={16} />
                  </button>
                  <button
                    type="button"
                    className="icon-only-command"
                    onClick={() => void handleOverlaySuspend(participant.id, 0)}
                    title={`Suspendre ${participant.displayName} pour ce tour`}
                    aria-label={`Suspendre ${participant.displayName} pour ce tour`}
                  >
                    <Pause size={16} />
                  </button>
                  <button
                    type="button"
                    className="icon-only-command"
                    onClick={() => void handleOverlaySuspend(participant.id, -1)}
                    title={`Suspendre ${participant.displayName} avec pénalité (-1 point)`}
                    aria-label={`Suspendre ${participant.displayName} avec pénalité (-1 point)`}
                  >
                    <MinusCircle size={16} />
                  </button>
                  <button
                    type="button"
                    className="icon-only-command danger"
                    onClick={() => void handleOverlayBan(participant.id)}
                    title={`Bannir ${participant.displayName}`}
                    aria-label={`Bannir ${participant.displayName}`}
                  >
                    <ShieldOff size={16} />
                  </button>
                </div>
              </div>
            ))
          )}
        </div>
      ) : null}

      {isTauriRuntime() && projectId && !showParticipants ? (
        <>
          {phase === "rule" ? (
            <div className="duel-phase" aria-label="Étape : tirage de la règle">
              <p className="credentials-note">Tirez ou choisissez la règle du prochain duel.</p>
              <button
                type="button"
                className="compact-command primary-soft"
                onClick={handleDrawRule}
              >
                <Shuffle size={16} />
                Tirer une règle au hasard
              </button>
              <div className="credential-field">
                <label htmlFor="duel-manual-rule">Ou choisir manuellement</label>
                <select
                  id="duel-manual-rule"
                  value={manualRuleId}
                  onChange={(event) => setManualRuleId(event.target.value)}
                >
                  <option value="">--</option>
                  {rules.map((rule) => (
                    <option key={rule.id} value={rule.id}>
                      {rule.name}
                    </option>
                  ))}
                </select>
              </div>
              <button
                type="button"
                className="compact-command"
                disabled={!manualRuleId}
                onClick={handleConfirmManualRule}
              >
                Confirmer
              </button>
            </div>
          ) : null}

          {phase === "players" ? (
            <div className="duel-phase" aria-label="Étape : tirage des joueurs">
              <p className="credentials-note">
                Règle en cours : <strong>{currentRule?.name ?? "?"}</strong>
              </p>
              {!draftPlayerAId || !draftPlayerBId ? (
                <button
                  type="button"
                  className="compact-command primary-soft"
                  onClick={handleDrawPlayers}
                >
                  <Shuffle size={16} />
                  Tirer 2 joueurs parmi la file
                </button>
              ) : (
                <>
                  <div className="duel-draft-players">
                    <div>
                      <strong>{participantName(draftPlayerAId)}</strong>
                      <button
                        type="button"
                        className="icon-only-command"
                        onClick={() => handleRerollSlot("a")}
                        title="Relancer ce joueur"
                        aria-label={`Relancer ${participantName(draftPlayerAId)}`}
                      >
                        <RefreshCw size={16} />
                      </button>
                    </div>
                    <span>vs</span>
                    <div>
                      <strong>{participantName(draftPlayerBId)}</strong>
                      <button
                        type="button"
                        className="icon-only-command"
                        onClick={() => handleRerollSlot("b")}
                        title="Relancer ce joueur"
                        aria-label={`Relancer ${participantName(draftPlayerBId)}`}
                      >
                        <RefreshCw size={16} />
                      </button>
                    </div>
                  </div>
                  <button
                    type="button"
                    className="compact-command primary-soft"
                    onClick={() => void handleConfirmPlayers()}
                  >
                    Confirmer le duel
                  </button>
                </>
              )}
            </div>
          ) : null}

          {phase === "duel" ? (
            <div className="duel-phase" aria-label="Étape : duel en cours">
              <p className="credentials-note">
                <strong>{participantName(workflow.playerAId)}</strong> vs{" "}
                <strong>{participantName(workflow.playerBId)}</strong> · Règle :{" "}
                <strong>{currentRule?.name ?? "?"}</strong>
              </p>

              <div className="duel-in-progress-columns">
                <div className="duel-next-rule">
                  <span className="metric-label">Prochaine règle</span>
                  <strong>{nextRule?.name ?? "Non tirée"}</strong>
                  <button type="button" className="compact-command" onClick={handleDrawNextRule}>
                    <Shuffle size={16} />
                    Tirer
                  </button>
                  <select
                    value={manualRuleId}
                    onChange={(event) => setManualRuleId(event.target.value)}
                    aria-label="Choisir manuellement la prochaine règle"
                  >
                    <option value="">--</option>
                    {rules.map((rule) => (
                      <option key={rule.id} value={rule.id}>
                        {rule.name}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    className="compact-command"
                    disabled={!manualRuleId}
                    onClick={handleConfirmManualNextRule}
                  >
                    Confirmer
                  </button>
                </div>

                <div className="duel-outcome">
                  <span className="metric-label">Résultat</span>
                  <button
                    type="button"
                    className="compact-command primary-soft"
                    onClick={() => void handleDeclareWinner(workflow.playerAId as string)}
                  >
                    Victoire {participantName(workflow.playerAId)}
                  </button>
                  <button
                    type="button"
                    className="compact-command primary-soft"
                    onClick={() => void handleDeclareWinner(workflow.playerBId as string)}
                  >
                    Victoire {participantName(workflow.playerBId)}
                  </button>
                  <button
                    type="button"
                    className="compact-command danger-soft"
                    onClick={() => void handleAbandonDuel()}
                  >
                    Duel abandonné
                  </button>
                </div>
              </div>
            </div>
          ) : null}

          {note ? <div className="automation-note">{note}</div> : null}
        </>
      ) : null}
    </article>
  );
}

interface ChatCommandPanelProps {
  platform: ChatPlatform;
  authorDisplayName: string;
  stablePlatformId: string;
  text: string;
  commandLog: ParsedChatCommand[];
  queueEntries: LocalQueueEntrySummary[];
  chatIntegrations: ChatIntegrationHealth[];
  mutation: string | null;
  scenarios: typeof mockChatScenarios;
  onPlatformChange(value: ChatPlatform): void;
  onAuthorDisplayNameChange(value: string): void;
  onStablePlatformIdChange(value: string): void;
  onTextChange(value: string): void;
  onUseScenario(index: number): void;
  onParseMessage(): void;
}

function ChatCommandPanel({
  platform,
  authorDisplayName,
  stablePlatformId,
  text,
  commandLog,
  queueEntries,
  chatIntegrations,
  mutation,
  scenarios,
  onPlatformChange,
  onAuthorDisplayNameChange,
  onStablePlatformIdChange,
  onTextChange,
  onUseScenario,
  onParseMessage
}: ChatCommandPanelProps) {
  const activeQueueEntries = queueEntries.filter((entry) => entry.leftAt === null);

  return (
    <article className="panel chat-panel" id="chat">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Chat</p>
          <h2>Commandes chat</h2>
        </div>
        <MessageSquare size={22} aria-hidden="true" />
      </div>

      <div className="chat-integration-list" aria-label="État des plateformes chat">
        {chatIntegrations.map((integration) => (
          <div className="chat-integration-row" key={integration.platform}>
            <div>
              <strong>{chatPlatformLabels[integration.platform]}</strong>
              <small>{chatIntegrationDetail(integration)}</small>
            </div>
            <span className={`chat-integration-state ${integration.state}`}>
              {chatIntegrationStateLabels[integration.state]}
            </span>
          </div>
        ))}
      </div>

      <form
        className="chat-form"
        onSubmit={(event) => {
          event.preventDefault();
          onParseMessage();
        }}
      >
        <label>
          Plateforme
          <select
            value={platform}
            onChange={(event) => onPlatformChange(event.target.value as ChatPlatform)}
          >
            {Object.entries(chatPlatformLabels).map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label>
          Pseudo chat
          <input
            type="text"
            value={authorDisplayName}
            onChange={(event) => onAuthorDisplayNameChange(event.target.value)}
            autoComplete="off"
          />
        </label>
        <label>
          ID stable
          <input
            type="text"
            value={stablePlatformId}
            onChange={(event) => onStablePlatformIdChange(event.target.value)}
            autoComplete="off"
          />
        </label>
        <div className="chat-message-row">
          <label>
            Message
            <input
              type="text"
              value={text}
              onChange={(event) => onTextChange(event.target.value)}
              autoComplete="off"
            />
          </label>
          <button
            type="submit"
            className="compact-command primary-soft"
            disabled={text.trim().length === 0}
            title="Appliquer le message chat"
            aria-label="Appliquer le message chat"
          >
            <MessageSquare size={16} />
            Appliquer
          </button>
        </div>
      </form>

      <div className="chat-scenarios" aria-label="Messages de test">
        {scenarios.map((scenario, index) => (
          <button
            type="button"
            className="compact-command"
            key={`${scenario.platform}-${scenario.authorStableId}-${scenario.text}`}
            onClick={() => onUseScenario(index)}
          >
            {scenario.label}
          </button>
        ))}
      </div>

      {mutation ? <div className="chat-note">{mutation}</div> : null}

      <div className="chat-queue-summary">
        <span className="metric-label">File SQLite</span>
        <strong>{activeQueueEntries.length}</strong>
      </div>

      {activeQueueEntries.length > 0 ? (
        <ul className="chat-queue-list" aria-label="Participants en file">
          {activeQueueEntries.slice(0, 6).map((entry) => (
            <li key={entry.id}>
              <span>{entry.participantDisplayName}</span>
              <time>{new Date(entry.joinedAt).toLocaleTimeString("fr")}</time>
            </li>
          ))}
        </ul>
      ) : (
        <AssetSlotImage slotId="queue.waiting" alt="" className="feedback-asset" />
      )}

      <ul className="chat-log">
        {commandLog.length > 0 ? (
          commandLog.map((command) => (
            <li key={command.messageId}>
              <div className="chat-log-main">
                <strong>{command.displayName}</strong>
                <small>{chatCommandDetail(command)}</small>
              </div>
              <span className={`chat-command-kind ${command.kind}`}>
                {chatCommandKindLabels[command.kind]}
              </span>
              {command.kind === "join" || command.kind === "leave" ? (
                <AssetSlotImage
                  slotId={command.kind === "join" ? "chat.join" : "chat.leave"}
                  alt=""
                  className="feedback-asset"
                />
              ) : null}
            </li>
          ))
        ) : (
          <li className="chat-empty">Aucun message analysé</li>
        )}
      </ul>
    </article>
  );
}

interface AutomationPanelProps {
  rules: AutomationRule[];
  rulesSummary: ProjectAutomationRulesSummary | null;
  rulesMutation: string | null;
  rulesDirty: boolean;
  validation: AutomationValidationSummary;
  executionPlan: AutomationExecutionPlan;
  selectedTrigger: AutomationTrigger;
  obsCatalogHealth: ObsCatalogHealth;
  obsCatalogSnapshot: ObsCatalogSnapshot | null;
  obsCatalogNote: string | null;
  run: AutomationRun | null;
  runEffects: AutomationRunEffect[];
  dispatchPlan: AutomationDispatchPlan;
  dispatchBatch: AutomationDispatchBatch | null;
  readinessReport: AutomationReadinessReport;
  runNote: string | null;
  mediaEnabled: boolean;
  reducedMotion: boolean;
  onSelectedTriggerChange(value: AutomationTrigger): void;
  onMediaEnabledChange(value: boolean): void;
  onReducedMotionChange(value: boolean): void;
  onSaveRules(): void;
  onResetRules(): void;
  onRuleEnabledChange(ruleId: string, enabled: boolean): void;
  onRuleTriggerChange(ruleId: string, trigger: AutomationTrigger): void;
  onSyncObsCatalog(): void;
  onArmExecutionPlan(): void;
  onCreateDispatchBatch(): void;
  onStepDecision(stepId: string, decision: AutomationRunDecision): void;
  obsEnabled: boolean;
}

function AutomationPanel({
  rules,
  rulesSummary,
  rulesMutation,
  rulesDirty,
  validation,
  executionPlan,
  selectedTrigger,
  obsCatalogHealth,
  obsCatalogSnapshot,
  obsCatalogNote,
  run,
  runEffects,
  dispatchPlan,
  dispatchBatch,
  readinessReport,
  runNote,
  mediaEnabled,
  reducedMotion,
  onSelectedTriggerChange,
  onMediaEnabledChange,
  onReducedMotionChange,
  onSaveRules,
  onResetRules,
  onRuleEnabledChange,
  onRuleTriggerChange,
  onSyncObsCatalog,
  onArmExecutionPlan,
  onCreateDispatchBatch,
  onStepDecision,
  obsEnabled
}: AutomationPanelProps) {
  const issuesByRule = new Map<string, AutomationValidationIssue[]>();

  for (const issue of validation.issues) {
    const ruleIssues = issuesByRule.get(issue.ruleId) ?? [];
    ruleIssues.push(issue);
    issuesByRule.set(issue.ruleId, ruleIssues);
  }

  const runResolvedStepCount =
    run?.steps.filter((step) => step.status !== "pending").length ?? 0;
  const obsCatalogSourceLabel = obsCatalogSnapshot
    ? obsCatalogStateLabels[obsCatalogHealth.state]
    : "Seed";
  const activeRuleCount = rules.filter((rule) => rule.enabled).length;
  const ruleSourceLabel = `${rulesSummary ? "SQLite" : "Seed"}${rulesDirty ? " modifié" : ""}`;

  return (
    <article className="panel automation-panel" id="automation">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Automation</p>
          <h2>{obsEnabled ? "OBS & médias" : "Médias"}</h2>
        </div>
        <Settings size={22} aria-hidden="true" />
      </div>

      <div className="automation-config-row">
        <div>
          <span className="metric-label">Règles</span>
          <strong>{ruleSourceLabel}</strong>
          <small>
            {rules.length} règle(s) · {activeRuleCount} active(s)
          </small>
        </div>
        <div className="automation-config-actions">
          <button
            type="button"
            className={`compact-command ${rulesDirty ? "primary-soft" : ""}`}
            onClick={onSaveRules}
            title="Sauvegarder les règles automation"
            aria-label="Sauvegarder les règles automation"
          >
            <Save size={16} />
            Sauver
          </button>
          <button
            type="button"
            className="compact-command"
            onClick={onResetRules}
            title="Restaurer les règles seed"
            aria-label="Restaurer les règles seed"
          >
            <RefreshCw size={16} />
            Seed
          </button>
        </div>
      </div>

      {rulesMutation ? <div className="automation-note">{rulesMutation}</div> : null}

      <div className="automation-trigger-row">
        <label>
          Déclencheur
          <select
            value={selectedTrigger}
            onChange={(event) => onSelectedTriggerChange(event.target.value as AutomationTrigger)}
          >
            {Object.entries(automationTriggerLabels).map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <button
          type="button"
          className="compact-command primary-soft"
          disabled={executionPlan.status !== "ready" || executionPlan.steps.length === 0}
          onClick={onArmExecutionPlan}
          title="Armer le plan semi-automatique"
          aria-label="Armer le plan semi-automatique"
        >
          <Play size={16} />
          Armer
        </button>
      </div>

      {runNote ? <div className="automation-note">{runNote}</div> : null}

      <div className="automation-toggles">
        <label className="toggle-row compact">
          <input
            type="checkbox"
            checked={mediaEnabled}
            onChange={(event) => onMediaEnabledChange(event.target.checked)}
          />
          Médias
        </label>
        <label className="toggle-row compact">
          <input
            type="checkbox"
            checked={reducedMotion}
            onChange={(event) => onReducedMotionChange(event.target.checked)}
          />
          Motion réduit
        </label>
      </div>

      {obsEnabled ? (
        <div className={`automation-obs-catalog ${obsCatalogHealth.state}`}>
          <div>
            <span className="metric-label">Catalogue OBS</span>
            <strong>{obsCatalogSourceLabel}</strong>
            <small>
              {obsCatalogHealth.sceneCount} scène(s) · {obsCatalogHealth.sourceCount} source(s) ·{" "}
              {formatObsCatalogSyncTime(obsCatalogHealth.lastSyncedAt)}
            </small>
          </div>
          <button
            type="button"
            className="compact-command"
            onClick={onSyncObsCatalog}
            title="Synchroniser le catalogue de scènes OBS"
            aria-label="Synchroniser le catalogue de scènes OBS"
          >
            <RefreshCw size={16} />
            Sync
          </button>
        </div>
      ) : null}

      {obsCatalogNote ? <div className="automation-note">{obsCatalogNote}</div> : null}

      <div className="automation-summary" aria-label="Résumé automation">
        <div>
          <span className="metric-label">Valides</span>
          <strong>{validation.validRuleCount}</strong>
        </div>
        <div>
          <span className="metric-label">Erreurs</span>
          <strong>{validation.errorCount}</strong>
        </div>
        <div>
          <span className="metric-label">Alertes</span>
          <strong>{validation.warningCount}</strong>
        </div>
      </div>

      <div className={`automation-readiness ${readinessReport.status}`}>
        <div>
          <span className="metric-label">Préparation</span>
          <strong>{automationReadinessStatusLabels[readinessReport.status]}</strong>
        </div>
        <span>
          {readinessReport.readyCount}/{readinessReport.checks.length} OK
        </span>
      </div>

      <ul className="automation-readiness-list" aria-label="Checklist de préparation automation">
        {readinessReport.checks.map((check) => (
          <li key={check.key}>
            <div className="automation-readiness-main">
              <strong>{check.label}</strong>
              <small>{check.message}</small>
            </div>
            <span className={`automation-readiness-status ${check.status}`}>
              {automationReadinessCheckStatusLabels[check.status]}
            </span>
          </li>
        ))}
      </ul>

      <div className={`automation-plan ${executionPlan.status}`}>
        <div>
          <span className="metric-label">Plan mock</span>
          <strong>
            {executionPlan.status === "ready"
              ? "Prêt"
              : executionPlan.status === "blocked"
                ? "Bloqué"
                : "Vide"}
          </strong>
        </div>
        <span>{executionPlan.steps.length} action(s)</span>
      </div>

      {executionPlan.steps.length > 0 ? (
        <ol className="automation-step-list" aria-label="Plan d'exécution mocké">
          {executionPlan.steps.slice(0, 6).map((step, index) => (
            <li key={step.id}>
              <span className="rank">{index + 1}</span>
              <div>
                <strong>{step.label}</strong>
                <small>
                  {step.ruleLabel} · {step.detail}
                </small>
              </div>
              <span className={`automation-confirmation ${step.requiresConfirmation ? "manual" : "auto"}`}>
                {step.requiresConfirmation ? "Confirmer" : "Auto"}
              </span>
              {step.kind === "media.play" ? (
                <AssetSlotImage slotId="automation.placeholder" alt="" className="feedback-asset" />
              ) : null}
            </li>
          ))}
        </ol>
      ) : null}

      {run ? (
        <div className={`automation-run ${run.status}`}>
          <div>
            <span className="metric-label">Run mock</span>
            <strong>{automationRunStatusLabels[run.status]}</strong>
          </div>
          <span>
            {runResolvedStepCount}/{run.steps.length} décidé(s)
          </span>
        </div>
      ) : null}

      {run?.steps.length ? (
        <ol className="automation-run-list" aria-label="Décisions du run mock">
          {run.steps.map((step, index) => (
            <li key={`${run.id}-${step.id}`}>
              <span className="rank">{index + 1}</span>
              <div className="automation-run-main">
                <strong>{step.label}</strong>
                <small>
                  {step.ruleLabel} · {step.detail}
                </small>
              </div>
              {step.status === "pending" ? (
                <div className="automation-run-actions">
                  <button
                    type="button"
                    className="icon-only-command approve"
                    onClick={() => onStepDecision(step.id, "confirm")}
                    title={`Confirmer ${step.label}`}
                    aria-label={`Confirmer ${step.label}`}
                  >
                    <CheckCircle2 size={16} />
                  </button>
                  <button
                    type="button"
                    className="icon-only-command danger"
                    onClick={() => onStepDecision(step.id, "skip")}
                    title={`Ignorer ${step.label}`}
                    aria-label={`Ignorer ${step.label}`}
                  >
                    <XCircle size={16} />
                  </button>
                </div>
              ) : (
                <span className={`automation-run-status ${step.status}`}>
                  {automationRunStepStatusLabels[step.status]}
                </span>
              )}
            </li>
          ))}
        </ol>
      ) : null}

      {run ? (
        <div className="automation-effect-summary">
          <div>
            <span className="metric-label">Effets mock</span>
            <strong>{runEffects.length}</strong>
          </div>
          <span>{runEffects.length === 0 ? "Aucune commande" : "Journal local"}</span>
        </div>
      ) : null}

      {runEffects.length > 0 ? (
        <ol className="automation-effect-list" aria-label="Journal des effets automation mockés">
          {runEffects.map((effect, index) => (
            <li key={effect.id}>
              <span className="rank">{index + 1}</span>
              <div className="automation-effect-main">
                <strong>{automationEffectKindLabels[effect.kind]}</strong>
                <small>
                  {effect.ruleLabel} · {effect.detail} ·{" "}
                  {formatObsCatalogSyncTime(effect.emittedAt)}
                </small>
              </div>
              <span className="automation-effect-status">Mock</span>
            </li>
          ))}
        </ol>
      ) : null}

      {run ? (
        <div className={`automation-dispatch-summary ${dispatchPlan.status}`}>
          <div>
            <span className="metric-label">Dispatch mock</span>
            <strong>{automationDispatchStatusLabels[dispatchPlan.status]}</strong>
          </div>
          <span>
            {dispatchPlan.readyCount}/{dispatchPlan.itemCount} prêt(s)
          </span>
        </div>
      ) : null}

      {dispatchPlan.items.length > 0 ? (
        <ol className="automation-dispatch-list" aria-label="Préparation du dispatch automation">
          {dispatchPlan.items.map((item, index) => (
            <li key={item.id}>
              <span className="rank">{index + 1}</span>
              <div className="automation-dispatch-main">
                <strong>{automationDispatchAdapterLabels[item.adapter]}</strong>
                <small>{item.message}</small>
              </div>
              <span className={`automation-dispatch-status ${item.status}`}>
                {item.mode
                  ? automationDispatchAvailabilityLabels[item.mode]
                  : automationDispatchAvailabilityLabels.unavailable}
              </span>
            </li>
          ))}
        </ol>
      ) : null}

      {run ? (
        <div className="automation-dispatch-toolbar">
          <button
            type="button"
            className="compact-command primary-soft"
            disabled={dispatchPlan.itemCount === 0}
            onClick={onCreateDispatchBatch}
            title="Émettre le dispatch en mode mock"
            aria-label="Émettre le dispatch en mode mock"
          >
            <Upload size={16} />
            Émettre mock
          </button>
        </div>
      ) : null}

      {dispatchBatch ? (
        <div className={`automation-dispatch-batch ${dispatchBatch.status}`}>
          <div>
            <span className="metric-label">Dernier dispatch</span>
            <strong>{automationDispatchBatchStatusLabels[dispatchBatch.status]}</strong>
          </div>
          <span>
            {dispatchBatch.mockedCount}/{dispatchBatch.itemCount} reçu(s)
          </span>
        </div>
      ) : null}

      {dispatchBatch?.receipts.length ? (
        <ol className="automation-receipt-list" aria-label="Reçus du dispatch automation mocké">
          {dispatchBatch.receipts.map((receipt, index) => (
            <li key={receipt.id}>
              <span className="rank">{index + 1}</span>
              <div className="automation-receipt-main">
                <strong>{automationDispatchAdapterLabels[receipt.adapter]}</strong>
                <small>
                  {receipt.message} · {formatObsCatalogSyncTime(receipt.dispatchedAt)}
                </small>
              </div>
              <span className={`automation-receipt-status ${receipt.status}`}>
                {automationDispatchReceiptStatusLabels[receipt.status]}
              </span>
            </li>
          ))}
        </ol>
      ) : null}

      <ul className="automation-rule-list" aria-label="Règles automation">
        {rules.map((rule) => {
          const ruleErrors =
            issuesByRule.get(rule.id)?.filter((issue) => issue.severity === "error").length ?? 0;
          const ruleWarnings =
            issuesByRule.get(rule.id)?.filter((issue) => issue.severity === "warning").length ?? 0;
          const state = !rule.enabled
            ? "disabled"
            : ruleErrors > 0
              ? "blocked"
              : ruleWarnings > 0
                ? "warning"
                : "ready";

          return (
            <li key={rule.id}>
              <div className="automation-rule-main">
                <label className="toggle-row compact automation-rule-toggle">
                  <input
                    type="checkbox"
                    checked={rule.enabled}
                    onChange={(event) => onRuleEnabledChange(rule.id, event.target.checked)}
                  />
                  <span>{rule.label}</span>
                </label>
                <div className="automation-rule-controls">
                  <select
                    value={rule.trigger}
                    onChange={(event) =>
                      onRuleTriggerChange(rule.id, event.target.value as AutomationTrigger)
                    }
                    aria-label={`Déclencheur de ${rule.label}`}
                  >
                    {Object.entries(automationTriggerLabels).map(([value, label]) => (
                      <option key={value} value={value}>
                        {label}
                      </option>
                    ))}
                  </select>
                  <small>{rule.actions.length} action(s)</small>
                </div>
              </div>
              <span className={`automation-state ${state}`}>
                {state === "disabled"
                  ? "Inactive"
                  : state === "blocked"
                    ? "Bloqué"
                    : state === "warning"
                      ? "Alerte"
                      : "Prêt"}
              </span>
            </li>
          );
        })}
      </ul>

      <ul className="automation-issue-list" aria-label="Problèmes automation">
        {validation.issues.length > 0 ? (
          validation.issues.slice(0, 6).map((issue) => (
            <li key={`${issue.ruleId}-${issue.actionId ?? issue.code}-${issue.message}`}>
              <span className={`automation-issue ${issue.severity}`}>
                {automationIssueCodeLabels[issue.code]}
              </span>
              <div>
                <strong>{issue.ruleId}</strong>
                <small>{issue.message}</small>
              </div>
            </li>
          ))
        ) : (
          <li className="automation-empty">Projet automation valide</li>
        )}
      </ul>
    </article>
  );
}

// UX-R8: "admin" exposes the tie-breaker configuration controls (organizer
// only); "live" hides them for a clean, audience-safe display -- both show
// the same full stat columns. The Dock's own leaderboard (DockView.tsx,
// UX-R7) is the genuinely reduced "compact" variant (name + points only);
// PublicViewPanel already covers "public" (publishes a snapshot to the
// self-hosted sync server). See docs/ux-corrective-roadmap.md UX-R8.
type LeaderboardPanelVariant = "admin" | "live";

interface LeaderboardPanelProps {
  rows: ReturnType<typeof computeLeaderboard>;
  settings: LeaderboardSettings;
  localProject?: ProjectSummary;
  leaderboardMutation: string | null;
  variant: LeaderboardPanelVariant;
  onTieBreakerChange(index: number, tieBreaker: LeaderboardTieBreaker): void;
  onVariantChange(variant: LeaderboardPanelVariant): void;
}

function LeaderboardPanel({
  rows,
  settings,
  localProject,
  leaderboardMutation,
  variant,
  onTieBreakerChange,
  onVariantChange
}: LeaderboardPanelProps) {
  const visibleTieBreakers = normalizeTieBreakers(settings.tieBreakers).slice(0, 4);

  return (
    <article className="panel leaderboard-panel" id="leaderboard">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Leaderboard</p>
          <h2>Classement</h2>
        </div>
        <div className="leaderboard-variant-switch" role="tablist" aria-label="Vue du classement">
          <button
            type="button"
            role="tab"
            aria-selected={variant === "admin"}
            className={variant === "admin" ? "selected" : ""}
            onClick={() => onVariantChange("admin")}
          >
            Admin
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={variant === "live"}
            className={variant === "live" ? "selected" : ""}
            onClick={() => onVariantChange("live")}
          >
            Live
          </button>
        </div>
        <Trophy size={22} aria-hidden="true" />
      </div>
      {variant === "admin" ? (
        <div className="leaderboard-controls">
          {visibleTieBreakers.map((tieBreaker, index) => (
            <label key={`${tieBreaker}-${index}`}>
              <span>{index + 1}</span>
              <select
                value={tieBreaker}
                onChange={(event) =>
                  onTieBreakerChange(index, event.target.value as LeaderboardTieBreaker)
                }
                disabled={!localProject}
                aria-label={`Critère classement ${index + 1}`}
              >
                {leaderboardTieBreakerOptions.map((option) => (
                  <option key={option} value={option}>
                    {leaderboardTieBreakerLabels[option]}
                  </option>
                ))}
              </select>
            </label>
          ))}
        </div>
      ) : null}
      {leaderboardMutation ? <div className="leaderboard-note">{leaderboardMutation}</div> : null}
      <div className="leaderboard-list-header">
        <span className="rank" />
        <span>Nom</span>
        <span title="Matchs joués" aria-label="Matchs joués">
          MJ
        </span>
        <span title="Victoires" aria-label="Victoires">
          V
        </span>
        <span title="Matchs nuls" aria-label="Matchs nuls">
          N
        </span>
        <span title="Défaites" aria-label="Défaites">
          D
        </span>
        <span title="Taux de victoire" aria-label="Taux de victoire">
          Taux
        </span>
        <span title="Points" aria-label="Points">
          Pts
        </span>
      </div>
      <ol className="leaderboard-list">
        {rows.slice(0, 6).map((row, index) => (
          <li key={row.participantId}>
            <span className="rank">{index + 1}</span>
            <span>{row.displayName}</span>
            <span>{row.played}</span>
            <span>{row.wins}</span>
            <span>{row.draws}</span>
            <span>{row.losses}</span>
            <span>{Math.round(row.winRate * 100)}%</span>
            <strong>{row.points} pts</strong>
          </li>
        ))}
      </ol>
    </article>
  );
}

function ActivityPanel({ events }: { events: DomainEvent[] }) {
  return (
    <article className="panel activity-panel">
      <div className="panel-heading">
        <div>
          <p className="eyebrow">Audit</p>
          <h2>Journal</h2>
        </div>
        <Eye size={22} aria-hidden="true" />
      </div>
      <ul className="activity-list">
        {events.slice(0, 6).map((event) => (
          <li key={event.id}>
            <RefreshCw size={16} aria-hidden="true" />
            <span>{eventTypeLabels[event.type] ?? event.type}</span>
            <time>{new Date(event.occurredAt).toLocaleTimeString("fr")}</time>
          </li>
        ))}
      </ul>
    </article>
  );
}
