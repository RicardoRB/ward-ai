import fs from 'fs';
import React from 'react';
import { b } from '../b';
import { a } from './a';
import type { T } from './types';
import './side-effect';

export const used = [a, b, fs, React];
export const text = "import z from './z';\nimport y from 'y';";
