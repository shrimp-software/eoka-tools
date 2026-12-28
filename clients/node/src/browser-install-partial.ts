import { stat } from 'node:fs/promises';

export async function partialSize(partialPath: string): Promise<number> {
  try { return (await stat(partialPath)).size; } catch { return 0; }
}
