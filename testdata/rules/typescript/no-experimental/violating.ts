import { early } from './util';

/** @experimental */
function trial(): number {
  return 1;
}

export const total = trial() + early();
