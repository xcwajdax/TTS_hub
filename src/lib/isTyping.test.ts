import { describe, expect, it } from "vitest";
import { isTyping } from "./isTyping";

function el(tag: string, attrs: Record<string, string> = {}, contentEditable = false) {
  return {
    tagName: tag.toUpperCase(),
    isContentEditable: contentEditable,
    getAttribute: (name: string) => attrs[name] ?? null,
  } as unknown as HTMLElement;
}

describe("isTyping", () => {
  it("returns false for null/undefined target", () => {
    expect(isTyping(null)).toBe(false);
  });

  it("returns true for INPUT", () => {
    expect(isTyping(el("input"))).toBe(true);
  });

  it("returns true for TEXTAREA", () => {
    expect(isTyping(el("textarea"))).toBe(true);
  });

  it("returns true for SELECT", () => {
    expect(isTyping(el("select"))).toBe(true);
  });

  it("returns true for contentEditable DIV", () => {
    expect(isTyping(el("div", {}, true))).toBe(true);
  });

  it("returns true for role=textbox", () => {
    expect(isTyping(el("div", { role: "textbox" }))).toBe(true);
  });

  it("returns false for plain DIV", () => {
    expect(isTyping(el("div"))).toBe(false);
  });

  it("returns false for BUTTON", () => {
    expect(isTyping(el("button"))).toBe(false);
  });
});
