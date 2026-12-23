/** The part of a keydown this file reads. */
type Keydown = Pick<KeyboardEvent, 'key' | 'altKey' | 'repeat' | 'target'>;

/** Whether this is macOS repeating a held order chord (Opt+Up or Opt+Down) outside a text field. */
function isHeldOrderChord({ key, altKey, repeat, target }: Keydown): boolean {
  if (!repeat || !altKey || (key !== 'ArrowUp' && key !== 'ArrowDown')) return false;
  return !(target instanceof Element && target.closest('input, textarea, [contenteditable]'));
}

/**
 * One press of an order chord moves one step, as its menu item does (triage row 8). macOS repeats
 * a held key equivalent, and at a fast key repeat a slightly long press took a layer to the top.
 * The webview gets the keydown before the menu does, and a prevented one never reaches the menu.
 * Binds no command: the menu still owns the chords. Returns the remover.
 */
export function dropOrderChordRepeats(target: Window = window): () => void {
  const onKeyDown = (e: KeyboardEvent) => {
    if (isHeldOrderChord(e)) e.preventDefault();
  };
  target.addEventListener('keydown', onKeyDown, true);
  return () => target.removeEventListener('keydown', onKeyDown, true);
}
