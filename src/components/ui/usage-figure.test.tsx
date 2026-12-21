import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import css from "@/styles/controls.css?raw";
import { UsageFigure } from "./usage-figure";

describe("UsageFigure (SPEC-0025 §3.2)", () => {
  it("shows used / total and is read as its label", () => {
    const { container } = render(
      <UsageFigure used="8,8 GB" total="16,0 GB" level="ok" label="8,8 gigabytes of 16,0 gigabytes used, All good" />,
    );
    const visible = container.querySelector("[aria-hidden='true']");
    expect(visible).toHaveTextContent("8,8 GB / 16,0 GB");
    expect(screen.getByText("8,8 gigabytes of 16,0 gigabytes used, All good")).toHaveClass("sr-only");
  });

  it.each([
    ["ok", "text-level-ok"],
    ["strained", "text-level-strained"],
    ["critical", "text-level-critical"],
  ] as const)("colours the used amount for %s, never the total", (level, cls) => {
    render(<UsageFigure used="23%" total="100%" level={level} label="x" />);
    expect(screen.getByText("23%")).toHaveClass("bb-usage-used", cls);
    expect(screen.getByText("/ 100%")).not.toHaveClass(cls);
  });

  it("the total is muted and the figures are tabular", () => {
    expect(css).toMatch(/\.bb-usage-total\s*\{[^}]*color:\s*var\(--bb-muted\);/);
    expect(css).toMatch(/\.bb-usage\s*\{[^}]*font-variant-numeric:\s*tabular-nums;/);
  });
});
