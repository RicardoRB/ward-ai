import { early } from './util';

/** @developerPreview */
function trial(): number {
  return 1;
}

export const total = trial() + early();
