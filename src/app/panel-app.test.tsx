import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { PanelApp } from "./panel-app";

describe("PanelApp", () => {
  it("renders the placeholder in Portuguese for pt-BR", () => {
    render(<PanelApp languages={["pt-BR"]} />);
    expect(screen.getByRole("heading", { name: "Breathbar" })).toBeInTheDocument();
    expect(screen.getByText("Em breve: como está o seu Mac.")).toBeInTheDocument();
  });

  it("renders the placeholder in English for en-US", () => {
    render(<PanelApp languages={["en-US"]} />);
    expect(screen.getByText("Coming soon: how your Mac is doing.")).toBeInTheDocument();
  });
});
