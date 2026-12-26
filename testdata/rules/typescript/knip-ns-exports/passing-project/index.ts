import * as lib from './passing';
import * as named from './passing-named';
import { viaName } from './passing-named';
import * as forward from './passing-reexport';

export { forwarded } from './passing-reexport';
export const value = [lib.used, named.viaNamespace, viaName, forward.read];
