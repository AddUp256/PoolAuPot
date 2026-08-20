import type { EntityId } from "./ids";
import type { Participant } from "./participants";
import type { RandomSource } from "./random";

export const DRAW_ENGINE_VERSION = "0.1.0";

export type ExclusionCode =
  | "inactive"
  | "banned"
  | "suspended"
  | "not_joined"
  | "cooldown"
  | "immediate_repeat";

export interface ParticipationHistoryEntry {
  participantId: EntityId;
  roundId: EntityId;
  roundIndex: number;
}

export interface DrawConfig {
  selectedCount: number;
  requireJoin: boolean;
  queueParticipantIds: EntityId[];
  cooldownRounds: number;
  preventImmediateRepeat: boolean;
  baseWeight: number;
  neverSelectedBonus: number;
  waitingRoundBonus: number;
  maxWaitingBonus: number;
}

export interface StructuredDrawBlockConfig {
  id: string;
  label: string;
  selectedCount: number;
}

export interface StructuredDrawPlan {
  id: string;
  label: string;
  blocks: StructuredDrawBlockConfig[];
}

export interface StructuredDrawBlockAudit {
  id: string;
  label: string;
  selectedCount: number;
  selectedParticipantIds: EntityId[];
}

export interface StructuredDrawAudit {
  id: string;
  label: string;
  totalSelectedCount: number;
  blocks: StructuredDrawBlockAudit[];
}

export interface WeightBreakdown {
  label: string;
  value: number;
}

export interface ExclusionReason {
  code: ExclusionCode;
  message: string;
}

export interface CandidateEvaluation {
  participant: Participant;
  eligible: boolean;
  exclusions: ExclusionReason[];
  weight: number;
  weightBreakdown: WeightBreakdown[];
}

export interface DrawPreview {
  candidates: CandidateEvaluation[];
  eligibleCount: number;
  excludedCount: number;
}

export type DrawAlgorithm =
  | "poolaupot.weighted-without-replacement.v1"
  | "poolaupot.structured-weighted-without-replacement.v1";

export interface DrawAudit {
  seed: string;
  algorithm: DrawAlgorithm;
  engineVersion: string;
  generatedAt: string;
  selectedParticipantIds: EntityId[];
  candidates: Array<{
    participantId: EntityId;
    eligible: boolean;
    exclusions: ExclusionReason[];
    weight: number;
    weightBreakdown: WeightBreakdown[];
  }>;
  structuredPlan?: StructuredDrawAudit;
}

export interface DrawRun {
  status: "completed" | "blocked";
  selectedParticipantIds: EntityId[];
  audit: DrawAudit;
  blockedReason?: string;
}

interface AvailableDrawCandidate {
  participantId: EntityId;
  weight: number;
}

export function previewDraw(
  participants: Participant[],
  config: DrawConfig,
  history: ParticipationHistoryEntry[] = []
): DrawPreview {
  const latestRoundIndex = history.reduce(
    (latest, entry) => Math.max(latest, entry.roundIndex),
    0
  );
  const latestRoundParticipantIds = new Set(
    history
      .filter((entry) => entry.roundIndex === latestRoundIndex)
      .map((entry) => entry.participantId)
  );
  const queue = new Set(config.queueParticipantIds);

  const candidates = participants.map((participant) => {
    const exclusions: ExclusionReason[] = [];

    if (participant.status === "banned") {
      exclusions.push({ code: "banned", message: "Participant banni" });
    } else if (participant.status === "suspended") {
      exclusions.push({ code: "suspended", message: "Participant suspendu pour ce tour" });
    } else if (participant.status !== "active") {
      exclusions.push({ code: "inactive", message: "Participant inactif" });
    }

    if (config.requireJoin && !queue.has(participant.id)) {
      exclusions.push({ code: "not_joined", message: "Absent de la file courante" });
    }

    if (config.preventImmediateRepeat && latestRoundParticipantIds.has(participant.id)) {
      exclusions.push({
        code: "immediate_repeat",
        message: "Déjà tiré à la manche précédente"
      });
    }

    const latestSelection = findLatestSelection(participant.id, history);
    const roundsSinceLastSelection = latestSelection
      ? latestRoundIndex - latestSelection.roundIndex
      : null;

    if (
      roundsSinceLastSelection !== null &&
      config.cooldownRounds > 0 &&
      roundsSinceLastSelection < config.cooldownRounds
    ) {
      exclusions.push({
        code: "cooldown",
        message: `Cooldown actif (${roundsSinceLastSelection}/${config.cooldownRounds})`
      });
    }

    const weightBreakdown = buildWeightBreakdown(
      config,
      latestRoundIndex,
      latestSelection?.roundIndex ?? null
    );
    const weight = exclusions.length > 0 ? 0 : sumWeights(weightBreakdown);

    return {
      participant,
      eligible: exclusions.length === 0 && weight > 0,
      exclusions,
      weight,
      weightBreakdown
    };
  });

  const eligibleCount = candidates.filter((candidate) => candidate.eligible).length;

  return {
    candidates,
    eligibleCount,
    excludedCount: candidates.length - eligibleCount
  };
}

export function runWeightedDraw(
  preview: DrawPreview,
  config: DrawConfig,
  random: RandomSource,
  now = new Date().toISOString()
): DrawRun {
  const available = buildAvailableCandidates(preview);

  if (available.length < config.selectedCount) {
    return {
      status: "blocked",
      selectedParticipantIds: [],
      blockedReason: `Tirage impossible: ${available.length} candidat(s) pour ${config.selectedCount} place(s).`,
      audit: createAudit(preview, random.seed, [], now)
    };
  }

  const result = selectWeightedCandidates(available, config.selectedCount, random);

  if (result.blockedReason) {
    return {
      status: "blocked",
      selectedParticipantIds: result.selectedParticipantIds,
      blockedReason: result.blockedReason,
      audit: createAudit(preview, random.seed, result.selectedParticipantIds, now)
    };
  }

  return {
    status: "completed",
    selectedParticipantIds: result.selectedParticipantIds,
    audit: createAudit(preview, random.seed, result.selectedParticipantIds, now)
  };
}

export function runStructuredWeightedDraw(
  preview: DrawPreview,
  plan: StructuredDrawPlan,
  random: RandomSource,
  now = new Date().toISOString()
): DrawRun {
  const available = buildAvailableCandidates(preview);
  const totalSelectedCount = plan.blocks.reduce(
    (total, block) => total + Math.max(0, block.selectedCount),
    0
  );

  if (totalSelectedCount <= 0) {
    return {
      status: "blocked",
      selectedParticipantIds: [],
      blockedReason: "Tirage impossible: le plan structuré ne contient aucune place.",
      audit: createAudit(preview, random.seed, [], now, "poolaupot.structured-weighted-without-replacement.v1", {
        id: plan.id,
        label: plan.label,
        totalSelectedCount,
        blocks: []
      })
    };
  }

  if (available.length < totalSelectedCount) {
    return {
      status: "blocked",
      selectedParticipantIds: [],
      blockedReason: `Tirage structuré impossible: ${available.length} candidat(s) pour ${totalSelectedCount} place(s).`,
      audit: createAudit(preview, random.seed, [], now, "poolaupot.structured-weighted-without-replacement.v1", {
        id: plan.id,
        label: plan.label,
        totalSelectedCount,
        blocks: []
      })
    };
  }

  const blocks: StructuredDrawBlockAudit[] = [];
  const selectedParticipantIds: EntityId[] = [];

  for (const block of plan.blocks) {
    const blockSelectedCount = Math.max(0, block.selectedCount);
    const result = selectWeightedCandidates(available, blockSelectedCount, random);
    const blockAudit: StructuredDrawBlockAudit = {
      id: block.id,
      label: block.label,
      selectedCount: blockSelectedCount,
      selectedParticipantIds: result.selectedParticipantIds
    };

    blocks.push(blockAudit);
    selectedParticipantIds.push(...result.selectedParticipantIds);

    if (result.blockedReason) {
      const structuredPlan = {
        id: plan.id,
        label: plan.label,
        totalSelectedCount,
        blocks
      };

      return {
        status: "blocked",
        selectedParticipantIds,
        blockedReason: result.blockedReason,
        audit: createAudit(
          preview,
          random.seed,
          selectedParticipantIds,
          now,
          "poolaupot.structured-weighted-without-replacement.v1",
          structuredPlan
        )
      };
    }
  }

  const structuredPlan = {
    id: plan.id,
    label: plan.label,
    totalSelectedCount,
    blocks
  };

  return {
    status: "completed",
    selectedParticipantIds,
    audit: createAudit(
      preview,
      random.seed,
      selectedParticipantIds,
      now,
      "poolaupot.structured-weighted-without-replacement.v1",
      structuredPlan
    )
  };
}

function buildWeightBreakdown(
  config: DrawConfig,
  latestRoundIndex: number,
  latestSelectionRoundIndex: number | null
): WeightBreakdown[] {
  const breakdown: WeightBreakdown[] = [{ label: "Base", value: config.baseWeight }];

  if (latestSelectionRoundIndex === null) {
    breakdown.push({ label: "Jamais tiré", value: config.neverSelectedBonus });
    return breakdown;
  }

  const waitingBonus = Math.min(
    Math.max(latestRoundIndex - latestSelectionRoundIndex, 0) * config.waitingRoundBonus,
    config.maxWaitingBonus
  );

  if (waitingBonus > 0) {
    breakdown.push({ label: "Attente", value: waitingBonus });
  }

  return breakdown;
}

function buildAvailableCandidates(preview: DrawPreview): AvailableDrawCandidate[] {
  return preview.candidates
    .filter((candidate) => candidate.eligible)
    .map((candidate) => ({
      participantId: candidate.participant.id,
      weight: candidate.weight
    }));
}

function selectWeightedCandidates(
  available: AvailableDrawCandidate[],
  selectedCount: number,
  random: RandomSource
): { selectedParticipantIds: EntityId[]; blockedReason?: string } {
  const selectedParticipantIds: EntityId[] = [];

  while (selectedParticipantIds.length < selectedCount) {
    const totalWeight = available.reduce((total, candidate) => total + candidate.weight, 0);

    if (totalWeight <= 0) {
      return {
        selectedParticipantIds,
        blockedReason: "Tirage impossible: tous les poids restants valent 0."
      };
    }

    const target = random.next() * totalWeight;
    let cursor = 0;
    const selectedIndex = available.findIndex((candidate) => {
      cursor += candidate.weight;
      return target < cursor;
    });
    const index = selectedIndex === -1 ? available.length - 1 : selectedIndex;
    const [selected] = available.splice(index, 1);
    selectedParticipantIds.push(selected.participantId);
  }

  return { selectedParticipantIds };
}

function findLatestSelection(
  participantId: EntityId,
  history: ParticipationHistoryEntry[]
): ParticipationHistoryEntry | undefined {
  return history
    .filter((entry) => entry.participantId === participantId)
    .sort((a, b) => b.roundIndex - a.roundIndex)[0];
}

function sumWeights(breakdown: WeightBreakdown[]): number {
  return Math.max(
    0,
    breakdown.reduce((total, item) => total + item.value, 0)
  );
}

function createAudit(
  preview: DrawPreview,
  seed: string,
  selectedParticipantIds: EntityId[],
  generatedAt: string,
  algorithm: DrawAlgorithm = "poolaupot.weighted-without-replacement.v1",
  structuredPlan?: StructuredDrawAudit
): DrawAudit {
  return {
    seed,
    algorithm,
    engineVersion: DRAW_ENGINE_VERSION,
    generatedAt,
    selectedParticipantIds,
    candidates: preview.candidates.map((candidate) => ({
      participantId: candidate.participant.id,
      eligible: candidate.eligible,
      exclusions: candidate.exclusions,
      weight: candidate.weight,
      weightBreakdown: candidate.weightBreakdown
    })),
    structuredPlan
  };
}
