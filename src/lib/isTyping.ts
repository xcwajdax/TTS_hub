/**
 * Sprawdza, czy fokus znajduje się w polu edycyjnym — żeby nie łapać
 * skrótów klawiaturowych (Delete, R, Spacja) gdy użytkownik pisze tekst.
 */
export function isTyping(target: EventTarget | null): boolean {
  if (!target) return false;
  const t = target as Partial<HTMLElement> & { tagName?: string };
  const tag = typeof t.tagName === "string" ? t.tagName.toUpperCase() : "";
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return true;
  if (t.isContentEditable) return true;
  if (typeof t.getAttribute === "function" && t.getAttribute("role") === "textbox") return true;
  return false;
}
