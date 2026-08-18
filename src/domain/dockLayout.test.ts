import { describe, expect, it } from "vitest";
import { dockLayoutForWidth, dockZonesForLayout } from "./dockLayout";

describe("dockLayoutForWidth", () => {
  it("is 'micro' below 340px", () => {
    expect(dockLayoutForWidth(320)).toBe("micro");
    expect(dockLayoutForWidth(339)).toBe("micro");
  });

  it("is 'compact' from 340px to 419px", () => {
    expect(dockLayoutForWidth(340)).toBe("compact");
    expect(dockLayoutForWidth(419)).toBe("compact");
  });

  it("is 'standard' from 420px to 499px", () => {
    expect(dockLayoutForWidth(420)).toBe("standard");
    expect(dockLayoutForWidth(499)).toBe("standard");
  });

  it("is 'full' at 500px and above", () => {
    expect(dockLayoutForWidth(500)).toBe("full");
    expect(dockLayoutForWidth(768)).toBe("full");
  });
});

describe("dockZonesForLayout", () => {
  it("shows only identity at 'micro'", () => {
    expect(dockZonesForLayout("micro")).toEqual({
      identity: true,
      secondary: false,
      health: false,
      activity: false
    });
  });

  it("adds the secondary block at 'compact', nothing more", () => {
    expect(dockZonesForLayout("compact")).toEqual({
      identity: true,
      secondary: true,
      health: false,
      activity: false
    });
  });

  it("adds compact health at 'standard', still no independent activity scroll", () => {
    expect(dockZonesForLayout("standard")).toEqual({
      identity: true,
      secondary: true,
      health: true,
      activity: false
    });
  });

  it("shows every zone at 'full'", () => {
    expect(dockZonesForLayout("full")).toEqual({
      identity: true,
      secondary: true,
      health: true,
      activity: true
    });
  });
});
