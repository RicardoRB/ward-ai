import * as lib from './violating';
import * as named from './violating-named';
import { viaName } from './violating-named';
import * as forward from './violating-reexport';

export const value = [lib.used, named.viaNamespace, viaName, forward.read];
