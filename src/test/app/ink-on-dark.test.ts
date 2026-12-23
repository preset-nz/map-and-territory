import { describe, expect, it } from 'vitest';
import type { RenderEnv } from '@/layers/types';
import { groundEnv } from '@/render/ground';
import type { SceneFrame } from '@/render/types';

describe('ink on dark', () => {
  it('asks nothing of the ground when the setting marks no terrain', () => {
    // no `ground` on the frame: every adapter takes its old path, so the frame is as it was
    expect(groundEnv({ layers: [] } as unknown as SceneFrame, {} as RenderEnv)).toBeUndefined();
  });
});
