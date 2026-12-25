import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { createTranslator } from "@/lib/i18n";
import { LocaleProvider } from "@/lib/i18n-context";
import type { Os } from "@/lib/os";
import { DEFAULT_SETTINGS } from "@/lib/settings";
import { MenuBarPage } from "./menu-bar-page";

function show(os: Os | undefined, displayMode: (typeof DEFAULT_SETTINGS)["displayMode"] = "c") {
  return render(
    <LocaleProvider locale="en" translate={createTranslator("en", undefined, os)}>
      <MenuBarPage
        shown={{ ...DEFAULT_SETTINGS, displayMode }}
        disabled={false}
        onPick={vi.fn()}
        os={os}
      />
    </LocaleProvider>,
  );
}

/** SPEC-0033 AC-10. */
describe("the page about the icon", () => {
  it.each([
    ["windows", "Windows shows only the icon near the clock. Point at it to read the details."],
    ["linux", "Here Breathbar shows only its icon. The details are in the panel."],
  ] as const)("on %s has the note and nothing to choose, also with a stored mode C", (os, note) => {
    show(os);
    expect(screen.getByRole("region", { name: "Display" })).toBeInTheDocument();
    expect(screen.getByText(note)).toBeInTheDocument();
    expect(screen.queryAllByRole("radio")).toHaveLength(0);
    expect(screen.queryAllByRole("group")).toHaveLength(0);
  });

  it.each(["macos", undefined] as const)("on macOS (%s) keeps the four modes and the metric", (os) => {
    show(os);
    const modes = screen
      .getAllByRole("radio")
      .filter((r) => r.getAttribute("name") === "displayMode");
    expect(modes.map((r) => r.getAttribute("value"))).toEqual(["a", "b", "c", "d"]);
    expect(modes[2]).toBeChecked();
    expect(screen.getByRole("group", { name: "Number shown" })).toBeInTheDocument();
    expect(screen.getByText(/On MacBooks with a notch/)).toBeInTheDocument();
  });
});
