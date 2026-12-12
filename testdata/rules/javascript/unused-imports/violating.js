import { readFile, writeFile } from 'node:fs/promises';
import Retrier from 'p-retry';
import * as path from 'node:path';

export async function copy(from, to) {
  const data = await readFile(from);
  await writeFile(to, data);
}
