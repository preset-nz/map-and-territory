// The paper edge's colour: the `--paper-edge` token (index.css), resolved here because the
// renderer reads no CSS or theme.

/** What the token resolves to now; undefined without the stylesheet. */
export function paperEdgeColour(): string | undefined {
  const value = getComputedStyle(document.documentElement).getPropertyValue('--paper-edge').trim();
  return value || undefined;
}

/** Calls `changed` when the theme on <html> changes (ux-kit's `.dark` class). */
export function onThemeChange(changed: () => void): () => void {
  const observer = new MutationObserver(changed);
  observer.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ['class', 'style'],
  });
  return () => observer.disconnect();
}
