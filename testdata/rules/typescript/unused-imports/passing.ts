import { readFile } from 'node:fs/promises';
import * as path from 'node:path';
import type { CopyOptions } from './options';
import Config, { Mode } from './config';
import './polyfill';
import { Injectable } from './di';
import { Base } from './base';
import type { Port } from './port';

// import Retrier from 'p-retry';
const note = "import Retrier from 'p-retry'";

@Injectable()
export class Adapter extends Base implements Port {}

export type { Mode };
export { Config };

export async function load(file: string, options: CopyOptions): Promise<string> {
  const resolved = path.resolve(file);
  const data = await readFile(resolved, 'utf8');
  return options ? note + data : data;
}
