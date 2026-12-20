import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useListNavigation } from "./use-list-navigation";

function List() {
  const onKeyDown = useListNavigation();
  return (
    <div>
      <button type="button">before</button>
      <ul data-nav-list onKeyDown={onKeyDown}>
        {["a", "b", "c"].map((x) => (
          <li key={x}>
            <button type="button" data-nav-item>
              {x}
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}

const btn = (name: string) => screen.getByRole("button", { name });

/** Fires a key on the focused element; returns whether it was prevented. */
function press(key: string): boolean {
  const target = document.activeElement ?? document.body;
  return !fireEvent.keyDown(target, { key });
}

describe("list navigation (AC-11)", () => {
  it("moves with the arrows, no wrap, Home/End to the ends", () => {
    render(<List />);
    btn("a").focus();
    expect(press("ArrowDown")).toBe(true);
    expect(document.activeElement).toBe(btn("b"));
    press("ArrowDown");
    expect(document.activeElement).toBe(btn("c"));
    expect(press("ArrowDown")).toBe(false);
    expect(document.activeElement).toBe(btn("c"));
    press("Home");
    expect(document.activeElement).toBe(btn("a"));
    expect(press("ArrowUp")).toBe(false);
    expect(document.activeElement).toBe(btn("a"));
    press("End");
    expect(document.activeElement).toBe(btn("c"));
    press("ArrowUp");
    expect(document.activeElement).toBe(btn("b"));
  });

  it("does not prevent keys outside a list, nor other keys", () => {
    render(<List />);
    btn("before").focus();
    expect(press("ArrowDown")).toBe(false);
    expect(document.activeElement).toBe(btn("before"));
    btn("a").focus();
    expect(press("Tab")).toBe(false);
    expect(press("x")).toBe(false);
  });
});
