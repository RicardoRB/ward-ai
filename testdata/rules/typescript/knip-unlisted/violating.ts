import { useState } from 'react';
import { gone } from 'lodash';
import type { Config } from '@acme/config';
import { fs } from 'node:fs';

export const value = useState ?? gone ?? fs;
export type Shape = Config;
import { leftPad } from 'left-pad';
import { other } from '@foo/bar';
import { agent } from '$lib/agent';
import { fmt } from '@utils/format';
export const padded = [leftPad, other, agent, fmt];
