// UX-R7: the Stream Dock's real breakpoints (see
// docs/ux-corrective-roadmap.md §4.2) -- a genuine content restructuring
// at each width, not a visual reflow of the same elements. Kept as a
// pure function so the four breakpoints are unit-testable without a DOM.
export type DockLayout = "micro" | "compact" | "standard" | "full";

export function dockLayoutForWidth(width: number): DockLayout {
  if (width < 340) {
    return "micro";
  }
  if (width < 420) {
    return "compact";
  }
  if (width < 500) {
    return "standard";
  }
  return "full";
}

export interface DockLayoutZones {
  /** Project identity + current state label -- always shown. */
  identity: boolean;
  /** A secondary block: queue/eligible counts. */
  secondary: boolean;
  /** Compact integration health (symbols, not just color). */
  health: boolean;
  /** Independently scrollable recent activity. */
  activity: boolean;
}

export function dockZonesForLayout(layout: DockLayout): DockLayoutZones {
  switch (layout) {
    case "micro":
      return { identity: true, secondary: false, health: false, activity: false };
    case "compact":
      return { identity: true, secondary: true, health: false, activity: false };
    case "standard":
      return { identity: true, secondary: true, health: true, activity: false };
    case "full":
      return { identity: true, secondary: true, health: true, activity: true };
  }
}
