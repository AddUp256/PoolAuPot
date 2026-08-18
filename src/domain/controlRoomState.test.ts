import { describe, expect, it } from "vitest";
import { deriveControlRoomState } from "./controlRoomState";

describe("deriveControlRoomState", () => {
  it("is 'attente_resultat' whenever a match is pending, regardless of everything else", () => {
    const result = deriveControlRoomState({
      participationOpen: true,
      eligibleCount: 4,
      selectedCount: 2,
      drawnSinceClose: true,
      pendingMatchCount: 1
    });

    expect(result.state).toBe("attente_resultat");
    expect(result.primaryAction).toBe("record_result");
  });

  it("is 'tirage_termine' once a draw completed since participation closed, before any match is pending", () => {
    const result = deriveControlRoomState({
      participationOpen: false,
      eligibleCount: 4,
      selectedCount: 2,
      drawnSinceClose: true,
      pendingMatchCount: 0
    });

    expect(result.state).toBe("tirage_termine");
    expect(result.primaryAction).toBe("open_participation");
  });

  it("is 'tirage_pret' when participation is closed with enough eligible participants and no draw yet", () => {
    const result = deriveControlRoomState({
      participationOpen: false,
      eligibleCount: 4,
      selectedCount: 2,
      drawnSinceClose: false,
      pendingMatchCount: 0
    });

    expect(result.state).toBe("tirage_pret");
    expect(result.primaryAction).toBe("run_official_draw");
  });

  it("is 'preparation' when participation is closed but not enough participants are eligible yet", () => {
    const result = deriveControlRoomState({
      participationOpen: false,
      eligibleCount: 1,
      selectedCount: 2,
      drawnSinceClose: false,
      pendingMatchCount: 0
    });

    expect(result.state).toBe("preparation");
    expect(result.primaryAction).toBe("open_participation");
  });

  it("is 'participation_ouverte' whenever participation is open and nothing is pending", () => {
    const result = deriveControlRoomState({
      participationOpen: true,
      eligibleCount: 0,
      selectedCount: 2,
      drawnSinceClose: false,
      pendingMatchCount: 0
    });

    expect(result.state).toBe("participation_ouverte");
    expect(result.primaryAction).toBe("close_participation");
  });

  it("treats selectedCount of 0 as never draw-ready, staying in preparation", () => {
    const result = deriveControlRoomState({
      participationOpen: false,
      eligibleCount: 5,
      selectedCount: 0,
      drawnSinceClose: false,
      pendingMatchCount: 0
    });

    expect(result.state).toBe("preparation");
  });
});
