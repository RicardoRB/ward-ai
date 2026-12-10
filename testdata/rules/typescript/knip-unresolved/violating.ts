import { gone } from './gone';
import type { Shape } from '../shape';
import { missing } from '@/missing';

export const value = gone ?? missing;
export type Result = Shape;
