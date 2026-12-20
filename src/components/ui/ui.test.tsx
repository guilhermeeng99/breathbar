import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Button } from "./button";
import { Chip } from "./chip";
import { Meter } from "./meter";
import { Section } from "./section";

describe("primitives (AC-12)", () => {
  it("Button is type=button with the hit-target class", () => {
    render(<Button variant="link">Go</Button>);
    const button = screen.getByRole("button", { name: "Go" });
    expect(button).toHaveAttribute("type", "button");
    expect(button).toHaveClass("bb-hit", "bb-button", "bb-button--link");
  });

  it("Button has a danger variant (SPEC-0014 §3.7)", () => {
    render(<Button variant="danger">Force</Button>);
    expect(screen.getByRole("button", { name: "Force" })).toHaveClass("bb-button--danger");
  });

  it("Section is labelled by its h2", () => {
    render(
      <Section id="apps-title" title="Who uses most" actions={<Button>Switch</Button>}>
        body
      </Section>,
    );
    const section = screen.getByRole("region", { name: "Who uses most" });
    expect(section).toHaveAttribute("aria-labelledby", "apps-title");
    expect(screen.getByRole("heading", { level: 2 })).toHaveAttribute("id", "apps-title");
  });

  it("Meter exposes its value and sets --bb-fill", () => {
    render(
      <Meter value={38} max={100} label="Memory" valueText="6,1 gigabytes, 38%" tone="strained" />,
    );
    const meter = screen.getByRole("meter", { name: "Memory" });
    expect(meter).toHaveAttribute("aria-valuemin", "0");
    expect(meter).toHaveAttribute("aria-valuemax", "100");
    expect(meter).toHaveAttribute("aria-valuenow", "38");
    expect(meter).toHaveAttribute("aria-valuetext", "6,1 gigabytes, 38%");
    expect(meter.style.getPropertyValue("--bb-fill")).toBe("38%");
    expect(meter).toHaveClass("bb-meter--strained");
  });

  it.each(["neutral", "strained", "critical"] as const)("Chip %s renders text with its tone", (tone) => {
    render(<Chip tone={tone}>label {tone}</Chip>);
    expect(screen.getByText(`label ${tone}`)).toHaveClass("bb-chip", `bb-chip--${tone}`);
  });
});
