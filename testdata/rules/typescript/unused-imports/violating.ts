import { readFile, writeFile } from 'node:fs/promises';
import Retrier from 'p-retry';
import * as path from 'node:path';
import type { CopyOptions } from './options';

export async function copy(from: string, to: string): Promise<void> {
  const data = await readFile(from);
  await writeFile(to, data);
}
