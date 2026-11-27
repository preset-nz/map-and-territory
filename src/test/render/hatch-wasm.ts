// Shared by the hatch tests: the kernel from the wasm `just wasm` builds, read with fs.
import fs from 'node:fs';
import path from 'node:path';
import { type HatchKernel, loadHatchKernel } from '@/lib/hatch-kernel';

export const WASM_PATH = path.resolve(__dirname, '../../render/wasm/hatch.wasm');

let kernel: Promise<HatchKernel> | null = null;

/** The kernel, loaded once per test file. Fails with the recipe to run when the wasm isn't built. */
export function testKernel(): Promise<HatchKernel> {
  if (!fs.existsSync(WASM_PATH)) {
    throw new Error(
      `${WASM_PATH} is missing: run \`just wasm\` (\`just check\` and \`just test\` do)`,
    );
  }
  kernel ??= loadHatchKernel(fs.readFileSync(WASM_PATH));
  return kernel;
}
