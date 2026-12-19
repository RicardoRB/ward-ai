import React from 'react';
import { b } from '../b';
import { a } from './a';
import type { T } from './types';
import './side-effect';
export type Alias = T;

export const used = [a, b, React];
export const text = "import z from './z';\nimport y from 'y';";
