import type { ExclusionReason, WeightBreakdown } from "./drawEngine";

export interface DrawAuditReplayCandidate {
  participantId: string;
  displayName: string;
  selected: boolean;
  eligible: boolean;
  weight: number;
  exclusions: ExclusionReason[];
  weightBreakdown: WeightBreakdown[];
}

export interface DrawAuditReplayBlock {
  id: string;
  label: string;
  selectedCount: number;
  selectedParticipantIds: string[];
  selectedNames: string[];
}

export interface DrawAuditReplayStructuredPlan {
  id: string;
  label: string;
  totalSelectedCount: number;
  blocks: DrawAuditReplayBlock[];
}

export interface DrawAuditReplaySummary {
  seed: string;
  algorithm: string;
  engineVersion: string;
  generatedAt: string;
  selectedParticipantIds: string[];
  selectedNames: string[];
  candidateCount: number;
  eligibleCount: number;
  excludedCount: number;
  totalEligibleWeight: number;
  candidates: DrawAuditReplayCandidate[];
  structuredPlan: DrawAuditReplayStructuredPlan | null;
}

export function summarizeDrawAuditReplay(
  audit: unknown,
  participantNamesById: ReadonlyMap<string, string>
): DrawAuditReplaySummary | null {
  if (!isRecord(audit)) {
    return null;
  }

  const seed = readString(audit.seed);
  const algorithm = readString(audit.algorithm);
  const engineVersion = readString(audit.engineVersion);
  const generatedAt = readString(audit.generatedAt);
  const selectedParticipantIds = readStringArray(audit.selectedParticipantIds);

  if (!seed || !algorithm || !engineVersion || !generatedAt || selectedParticipantIds.length === 0) {
    return null;
  }

  const selectedOrder = new Map(
    selectedParticipantIds.map((participantId, index) => [participantId, index])
  );
  const candidates = readCandidates(audit.candidates, participantNamesById, selectedOrder);
  const eligibleCount = candidates.filter((candidate) => candidate.eligible).length;
  const totalEligibleWeight = candidates.reduce(
    (total, candidate) => total + (candidate.eligible ? candidate.weight : 0),
    0
  );

  return {
    seed,
    algorithm,
    engineVersion,
    generatedAt,
    selectedParticipantIds,
    selectedNames: selectedParticipantIds.map(
      (participantId) => participantNamesById.get(participantId) ?? participantId
    ),
    candidateCount: candidates.length,
    eligibleCount,
    excludedCount: candidates.length - eligibleCount,
    totalEligibleWeight,
    candidates,
    structuredPlan: readStructuredPlan(audit.structuredPlan, participantNamesById)
  };
}

function readCandidates(
  value: unknown,
  participantNamesById: ReadonlyMap<string, string>,
  selectedOrder: ReadonlyMap<string, number>
): DrawAuditReplayCandidate[] {
  if (!Array.isArray(value)) {
    return [];
  }

  return value
    .filter(isRecord)
    .map((candidate) => {
      const participantId = readString(candidate.participantId);

      if (!participantId) {
        return null;
      }

      return {
        participantId,
        displayName: participantNamesById.get(participantId) ?? participantId,
        selected: selectedOrder.has(participantId),
        eligible: candidate.eligible === true,
        weight: readNumber(candidate.weight) ?? 0,
        exclusions: readExclusions(candidate.exclusions),
        weightBreakdown: readWeightBreakdown(candidate.weightBreakdown)
      };
    })
    .filter((candidate): candidate is DrawAuditReplayCandidate => candidate !== null)
    .sort((left, right) => {
      if (left.selected !== right.selected) {
        return left.selected ? -1 : 1;
      }

      if (left.selected && right.selected) {
        return selectedOrder.get(left.participantId)! - selectedOrder.get(right.participantId)!;
      }

      if (left.eligible !== right.eligible) {
        return left.eligible ? -1 : 1;
      }

      if (left.weight !== right.weight) {
        return right.weight - left.weight;
      }

      return left.displayName.localeCompare(right.displayName, "fr");
    });
}

function readExclusions(value: unknown): ExclusionReason[] {
  if (!Array.isArray(value)) {
    return [];
  }

  return value.filter(isRecord).map((item) => ({
    code: (readString(item.code) ?? "inactive") as ExclusionReason["code"],
    message: readString(item.message) ?? "Exclusion sans détail"
  }));
}

function readWeightBreakdown(value: unknown): WeightBreakdown[] {
  if (!Array.isArray(value)) {
    return [];
  }

  return value.filter(isRecord).map((item) => ({
    label: readString(item.label) ?? "Poids",
    value: readNumber(item.value) ?? 0
  }));
}

function readStructuredPlan(
  value: unknown,
  participantNamesById: ReadonlyMap<string, string>
): DrawAuditReplayStructuredPlan | null {
  if (!isRecord(value)) {
    return null;
  }

  const id = readString(value.id);
  const label = readString(value.label);
  const blocks = readStructuredBlocks(value.blocks, participantNamesById);

  if (!id || !label || blocks.length === 0) {
    return null;
  }

  return {
    id,
    label,
    totalSelectedCount: readNumber(value.totalSelectedCount) ?? 0,
    blocks
  };
}

function readStructuredBlocks(
  value: unknown,
  participantNamesById: ReadonlyMap<string, string>
): DrawAuditReplayBlock[] {
  if (!Array.isArray(value)) {
    return [];
  }

  return value.filter(isRecord).flatMap((block) => {
    const id = readString(block.id);
    const label = readString(block.label);
    const selectedParticipantIds = readStringArray(block.selectedParticipantIds);

    if (!id || !label) {
      return [];
    }

    return [
      {
        id,
        label,
        selectedCount: readNumber(block.selectedCount) ?? selectedParticipantIds.length,
        selectedParticipantIds,
        selectedNames: selectedParticipantIds.map(
          (participantId) => participantNamesById.get(participantId) ?? participantId
        )
      }
    ];
  });
}

function readStringArray(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((item): item is string => typeof item === "string") : [];
}

function readString(value: unknown): string | null {
  return typeof value === "string" && value.length > 0 ? value : null;
}

function readNumber(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
