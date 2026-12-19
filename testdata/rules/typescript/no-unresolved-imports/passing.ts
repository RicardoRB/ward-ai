import type { infer as inferred } from './lib';
import { declared, listed, destructured, second, generated, forwarded } from './lib';
import { ghost, phantom } from './legacy';
import { open } from './open';
import { Shape } from './typedef';
import { renamed as local } from './lib';

export const all = [declared, listed, destructured, second, generated, forwarded, ghost, phantom, open, local];
export type Alias = Shape;
export type Inferred = inferred;
