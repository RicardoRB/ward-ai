import { readFile } from 'node:fs/promises';
import * as path from 'node:path';
import Config from './config.js';
import './polyfill.js';

// import Retrier from 'p-retry';
const note = "import Retrier from 'p-retry'";

export { Config };

export async function load(file) {
  const resolved = path.resolve(file);
  const data = await readFile(resolved, 'utf8');
  return note + data;
}
