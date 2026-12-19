import { fresh } from './util';

/** @deprecated */
function stale(): number {
  return 1;
}

export function run(stale: number): number {
  return stale + fresh();
}

export const holder = { stale: 2 };
export const read = holder.stale;
export { stale };
