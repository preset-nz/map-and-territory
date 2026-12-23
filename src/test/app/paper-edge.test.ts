// The app resolves the paper edge's token and follows the theme (triage row 2).
import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { onThemeChange, paperEdgeColour } from '@/app/scene/paper-edge';

const root = document.documentElement;

afterEach(() => {
  root.removeAttribute('class');
  root.removeAttribute('style');
});

describe('the paper edge token', () => {
  it('is what the document resolves it to now', () => {
    expect(paperEdgeColour()).toBeUndefined();
    root.style.setProperty('--paper-edge', ' oklch(0.2 0.012 215)');
    expect(paperEdgeColour()).toBe('oklch(0.2 0.012 215)');
  });

  it('is an alias of ux-kit tokens in light and in dark, with no colour of its own', () => {
    const css = readFileSync('src/index.css', 'utf8');
    expect(css).toMatch(/:root\s*{[^}]*--paper-edge:\s*var\(--foreground\)/);
    expect(css).toMatch(/\.dark\s*{[^}]*--paper-edge:\s*var\(--muted-foreground\)/);
  });

  it('is announced again when the theme class changes, until unsubscribed', async () => {
    const changed = vi.fn();
    const stop = onThemeChange(changed);
    root.classList.add('dark');
    await vi.waitFor(() => expect(changed).toHaveBeenCalledTimes(1));
    stop();
    root.classList.remove('dark');
    await new Promise((r) => setTimeout(r, 0));
    expect(changed).toHaveBeenCalledTimes(1);
  });
});
