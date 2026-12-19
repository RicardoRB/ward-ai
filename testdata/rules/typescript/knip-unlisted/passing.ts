import { useState } from 'react';
import { describe } from 'vitest';
import path from 'path';
import { b } from '@/lib/b';
import { config } from '@config';
import type { Dictionary } from 'lodash';
import { value } from './passing';

export type Table = Dictionary<string>;
export const again = value ?? useState ?? describe ?? path ?? b ?? config;
