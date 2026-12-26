import { present, missing } from './lib';
import { lost as renamed } from './wide';
import { default as fallback, gone } from './wide';

export const all = [present, missing, renamed, fallback, gone];
