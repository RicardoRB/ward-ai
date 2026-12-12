import fs from 'fs';
import React from 'react';

import '../polyfill';
import { a } from './a';
import { b } from './b';
// import z from 'a';
import { c } from './c';

export const used = [a, b, c, fs, React];
export const text = "import z from 'a';\nimport y from 'a';";
