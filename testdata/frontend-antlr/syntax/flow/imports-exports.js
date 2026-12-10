// @flow
import type { A, B } from './types';
import type Default from './default';
import typeof TheModule from './module';
import typeof { run } from './runner';
import { type C, typeof D, value, type E as F } from './mixed';
import { type OnlyType } from './only';
import type * as Everything from './all';
export type { A, B };
export type { G } from './more';
export type * from './star';
export { value };
export default function main(): void {}
