import { useEffect, useMemo, useState } from "react";
import { computeLeaderboard, type MatchResult } from "./domain/leaderboard";
import type { Participant } from "./domain/participants";
import { dockLayoutForWidth, dockZonesForLayout } from "./domain/dockLayout";
import {
  isTauriRuntime,
  listLocalProjects,
  listProjectMatches,
  listProjectParticipants,
  listProjectQueueEntries,
  readDatabaseHealth,
  type LocalParticipantSummary,
  type MatchSummary,
  type PersistenceHealth,
  type ProjectSummary
} from "./infrastructure/localPersistence";

// UX-R7: the Stream Dock is a standalone window (see tauri.conf.json's
// "dock" window, hidden by default and shown on demand), not a resized
// copy of the Control Room. See docs/ux-corrective-roadmap.md UX-R7 for
// why it's scoped as a read-only monitoring companion rather than a
// second live control surface: participation open/closed and the draw
// preview are ephemeral, main-window-only React state today with no
// persistence or cross-window sync -- mirroring them here would need a
// real sync layer, which is out of scope for this phase.
const REFRESH_INTERVAL_MS = 5000;

interface DockData {
  project: ProjectSummary | null;
  health: PersistenceHealth | null;
  queueActiveCount: number;
  participantCount: number;
  leaderboardTop: { displayName: string; points: number }[];
}

async function loadDockData(): Promise<DockData> {
  if (!isTauriRuntime()) {
    return { project: null, health: null, queueActiveCount: 0, participantCount: 0, leaderboardTop: [] };
  }

  const [projects, health] = await Promise.all([listLocalProjects(), readDatabaseHealth()]);
  const project = [...projects].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt))[0] ?? null;

  if (!project) {
    return { project: null, health, queueActiveCount: 0, participantCount: 0, leaderboardTop: [] };
  }

  const [participants, queueEntries, matches] = await Promise.all([
    listProjectParticipants(project.id),
    listProjectQueueEntries(project.id),
    listProjectMatches(project.id)
  ]);

  const leaderboardTop = computeDockLeaderboard(participants, matches).slice(0, 5);

  return {
    project,
    health,
    queueActiveCount: queueEntries.filter((entry) => entry.state === "active").length,
    participantCount: participants.length,
    leaderboardTop
  };
}

function computeDockLeaderboard(
  participants: LocalParticipantSummary[],
  matches: MatchSummary[]
): { displayName: string; points: number }[] {
  const domainParticipants: Participant[] = participants.map((participant) => ({
    id: participant.id,
    displayName: participant.displayName,
    normalizedGameName: participant.normalizedGameName,
    status: participant.status,
    identities: [],
    createdAt: participant.createdAt,
    updatedAt: participant.updatedAt
  }));
  const domainMatches: MatchResult[] = matches
    .filter((match) => match.status === "completed")
    .map((match) => ({
      id: match.id,
      participantAId: match.participantAId,
      participantBId: match.participantBId,
      winnerId: match.winnerId,
      isForfeit: match.resultType === "forfeit"
    }));

  return computeLeaderboard(domainParticipants, domainMatches).map((row) => ({
    displayName: row.displayName,
    points: row.points
  }));
}

function useWindowWidth(): number {
  const [width, setWidth] = useState(() => (typeof window === "undefined" ? 500 : window.innerWidth));

  useEffect(() => {
    function handleResize() {
      setWidth(window.innerWidth);
    }
    window.addEventListener("resize", handleResize);
    return () => window.removeEventListener("resize", handleResize);
  }, []);

  return width;
}

export function DockView() {
  const width = useWindowWidth();
  const layout = dockLayoutForWidth(width);
  const zones = dockZonesForLayout(layout);
  const [data, setData] = useState<DockData>({
    project: null,
    health: null,
    queueActiveCount: 0,
    participantCount: 0,
    leaderboardTop: []
  });

  useEffect(() => {
    let cancelled = false;

    async function refresh() {
      const next = await loadDockData();
      if (!cancelled) {
        setData(next);
      }
    }

    void refresh();
    const interval = setInterval(() => void refresh(), REFRESH_INTERVAL_MS);
    return () => {
      cancelled = true;
      clearInterval(interval);
    };
  }, []);

  const stateLabel = useMemo(() => {
    if (!data.project) {
      return "Aucun projet";
    }
    if (data.queueActiveCount > 0) {
      return "File active";
    }
    return "En veille";
  }, [data.project, data.queueActiveCount]);

  return (
    <div className={`dock-view ${layout}`} aria-label="Stream Dock">
      {zones.identity ? (
        <div className="dock-view-identity">
          <strong>{data.project?.name ?? "PoolAuPot"}</strong>
          <span>{stateLabel}</span>
        </div>
      ) : null}

      {zones.secondary ? (
        <div className="dock-view-secondary">
          <div>
            <span className="metric-value">{data.queueActiveCount}</span>
            <span className="metric-label">en file</span>
          </div>
          <div>
            <span className="metric-value">{data.participantCount}</span>
            <span className="metric-label">participants</span>
          </div>
        </div>
      ) : null}

      {zones.health ? (
        <div className="dock-view-health">
          {data.health?.mode === "tauri-sqlite" ? "● SQLite connecté" : "○ Prévisualisation"}
        </div>
      ) : null}

      {zones.activity ? (
        <ul className="dock-view-leaderboard" aria-label="Classement compact">
          {data.leaderboardTop.map((row, index) => (
            <li key={`${row.displayName}-${index}`}>
              <span>
                {index + 1}. {row.displayName}
              </span>
              <strong>{row.points} pts</strong>
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
