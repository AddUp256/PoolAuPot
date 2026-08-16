import { act, render } from "@testing-library/react";
import { axe } from "jest-axe";
import { describe, expect, it } from "vitest";
import { App } from "./App";

describe("App accessibility", () => {
  it("has no automatically detectable accessibility violations", async () => {
    const { container } = render(<App />);

    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });

    const results = await axe(container);

    expect(results).toHaveNoViolations();
  });
});
