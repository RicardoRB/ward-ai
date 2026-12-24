import type { infer as inferred } from './lib';
import { declared, listed, destructured, second, generated, forwarded } from './lib';
import { ghost, phantom } from './legacy';
import { open } from './open';
import { Shape } from './typedef';
import { renamed as local } from './lib';

export const all = [declared, listed, destructured, second, generated, forwarded, ghost, phantom, open, local];
export type Alias = Shape;
export type Inferred = inferred;
import { make, type Shape } from './b1.js';
import type { Shape as Again } from './b1';
import { run, type Options } from './esm.mjs';
import { run as other, type Level } from './common.cjs';
import { start, type Kit } from './kit';
import { start as direct, type Kit as DirectKit } from './kit/index.js';
import { make as barrelled, type Shape as Barrelled } from './barrel';
export const extra = [make, run, other, start, direct, barrelled];
export type Extra = [Shape, Again, Options, Level, Kit, DirectKit, Barrelled];
