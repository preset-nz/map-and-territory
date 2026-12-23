// @vitest-environment jsdom
// Triage row 8: a held Opt+Up repeated Bring Forward until the layer was on top. The chord must
// do what its menu item does, one step a press. Menu and chord share one native action, so the
// webview's whole part is to drop the repeats before the menu sees them.
import { createChannel, createMirror, type PomBackend, PomProvider } from '@preset.nz/pom';
import { fireEvent, renderHook } from '@testing-library/react';
import { createElement, type ReactNode } from 'react';
import { ChannelProvider } from '@/app/document';
import { useSceneBindings } from '@/app/scene/commands';

/** The scene bindings as the app mounts them, over a document that is never asked for. */
function mountBindings() {
  const backend: PomBackend = {
    connect: async () => null,
    view: async () => ({ seq: 0, generation: 0, schema: { categories: [], types: [] }, rows: [] }),
    status: async () => ({
      seq: 0,
      generation: 0,
      history: { canUndo: false, canRedo: false, undoLabel: null, redoLabel: null },
    }),
    commands: async () => [],
    run: async () => {
      throw new Error('a keydown runs no command');
    },
    undo: async () => null,
    redo: async () => null,
  };
  const mirror = createMirror(backend);
  const channel = createChannel(backend);
  const wrapper = ({ children }: { children: ReactNode }) =>
    createElement(PomProvider, { mirror }, createElement(ChannelProvider, { channel }, children));
  return renderHook(() => useSceneBindings(), { wrapper });
}

/** Whether a keydown still reaches the menu: WKWebView passes it on unless it was prevented. */
const reachesMenu = (init: KeyboardEventInit, target: Element = document.body) =>
  fireEvent.keyDown(target, { altKey: true, ...init });

describe('the layer order chords', () => {
  it.each([
    ['Opt+Up', 'ArrowUp', false],
    ['Opt+Down', 'ArrowDown', false],
    ['Opt+Shift+Up', 'ArrowUp', true],
    ['Opt+Shift+Down', 'ArrowDown', true],
  ])('%s reaches the menu once a press, however long it is held', (_, key, shiftKey) => {
    mountBindings();
    expect(reachesMenu({ key, shiftKey })).toBe(true);
    expect(reachesMenu({ key, shiftKey, repeat: true })).toBe(false);
    expect(reachesMenu({ key, shiftKey, repeat: true })).toBe(false);
    expect(reachesMenu({ key, shiftKey })).toBe(true);
  });

  it('leaves other held keys and text fields alone, and goes away with the bindings', () => {
    const view = mountBindings();
    expect(reachesMenu({ key: 'ArrowUp', altKey: false, repeat: true })).toBe(true);
    expect(reachesMenu({ key: 'ArrowLeft', repeat: true })).toBe(true);
    const input = document.body.appendChild(document.createElement('input'));
    expect(reachesMenu({ key: 'ArrowUp', repeat: true }, input)).toBe(true);
    input.remove();
    view.unmount();
    expect(reachesMenu({ key: 'ArrowUp', repeat: true })).toBe(true);
  });
});
