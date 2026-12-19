import { retired, fresh } from './util';
import * as util from './util';

/** @deprecated use fresh */
function stale(): number {
  return 1;
}

/** @deprecated */
interface OldShape {
  id: string;
}

export const total = stale() + retired() + util.retired() + fresh();
export const shape: OldShape = { id: 'a' };
