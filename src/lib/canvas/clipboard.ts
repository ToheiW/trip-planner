export type ParsedClipboardContent =
  | { kind: "url"; url: string; defaultTitle: string }
  | { kind: "text"; text: string };

export function parseClipboardContent(
  rawText: string | null | undefined
): ParsedClipboardContent | null {
  const trimmed = rawText?.trim();
  if (!trimmed) return null;

  if (/^https?:\/\/\S+$/i.test(trimmed)) {
    try {
      const parsed = new URL(trimmed);
      if (parsed.protocol === "http:" || parsed.protocol === "https:") {
        const domain = parsed.hostname.replace(/^www\./i, "");
        return {
          kind: "url",
          url: trimmed,
          defaultTitle: domain || trimmed,
        };
      }
    } catch {
      // Fall through to plain text if URL parsing fails
    }
  }

  return { kind: "text", text: trimmed };
}

export function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") {
    return true;
  }
  return target.isContentEditable;
}
