import { stable } from './util';

/** A plain note that talks about the experimental state in prose. */
function trial(): number {
  return 1;
}

export const total = trial() + stable();
