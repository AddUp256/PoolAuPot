// UX-R6: the Control Room's dominant-action banner (see
// docs/ux-corrective-roadmap.md §4.1 and UX-R6). Every state here is
// derived from data the app already tracks -- nothing new is persisted,
// consistent with the mission's own instruction that this state must be
// derived, not stored.
//
// The mission's brief lists nine states (preparation, participation
// ouverte/fermee, tirage pret/termine, attente joueurs, partie en cours,
// attente resultat, inter partie). This engine has no automatic
// draw-to-match pipeline -- an official draw and a match record are
// independent entities, not linked 1:1 -- so "attente joueurs" and
// "partie en cours" can't be told apart from "tirage termine" without
// inventing a signal that doesn't exist. This collapses honestly to five
// states instead of forcing a fake distinction.
export type ControlRoomState =
  | "preparation"
  | "participation_ouverte"
  | "tirage_pret"
  | "tirage_termine"
  | "attente_resultat";

export type ControlRoomPrimaryAction =
  | "open_participation"
  | "close_participation"
  | "run_official_draw"
  | "record_result";

export interface ControlRoomStateInput {
  participationOpen: boolean;
  eligibleCount: number;
  selectedCount: number;
  /** True once an official draw has completed since participation was
   * last closed -- reset when participation reopens. Ephemeral UI state,
   * not persisted (see module note above). */
  drawnSinceClose: boolean;
  pendingMatchCount: number;
}

export interface ControlRoomStateDerivation {
  state: ControlRoomState;
  label: string;
  detail: string;
  primaryAction: ControlRoomPrimaryAction;
  primaryActionLabel: string;
}

export function deriveControlRoomState(input: ControlRoomStateInput): ControlRoomStateDerivation {
  if (input.pendingMatchCount > 0) {
    return {
      state: "attente_resultat",
      label: "En attente de résultat",
      detail: `${input.pendingMatchCount} match(s) en attente de résultat`,
      primaryAction: "record_result",
      primaryActionLabel: "Saisir le résultat"
    };
  }

  if (!input.participationOpen && input.drawnSinceClose) {
    return {
      state: "tirage_termine",
      label: "Tirage effectué",
      detail: "Dernier tirage enregistré, prêt pour la manche suivante",
      primaryAction: "open_participation",
      primaryActionLabel: "Rouvrir la participation"
    };
  }

  if (!input.participationOpen && input.selectedCount > 0 && input.eligibleCount >= input.selectedCount) {
    return {
      state: "tirage_pret",
      label: "Prêt pour le tirage",
      detail: `${input.eligibleCount} participant(s) éligible(s)`,
      primaryAction: "run_official_draw",
      primaryActionLabel: "Lancer le tirage officiel"
    };
  }

  if (!input.participationOpen) {
    return {
      state: "preparation",
      label: "Préparation",
      detail: `${input.eligibleCount}/${input.selectedCount} participant(s) éligible(s)`,
      primaryAction: "open_participation",
      primaryActionLabel: "Ouvrir la participation"
    };
  }

  return {
    state: "participation_ouverte",
    label: "Participation ouverte",
    detail: `${input.eligibleCount} participant(s) éligible(s)`,
    primaryAction: "close_participation",
    primaryActionLabel: "Fermer la participation"
  };
}
