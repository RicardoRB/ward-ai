import { present, missing } from './lib';
import { lost as renamed } from './wide';
import { default as fallback, gone } from './wide';

export const all = [present, missing, renamed, fallback, gone];
import { make, type Missing } from './b1.js';
import { nothing } from './kit/index.js';
import { absent } from './barrel';
export const more = [make, nothing, absent];
export type More = Missing;
