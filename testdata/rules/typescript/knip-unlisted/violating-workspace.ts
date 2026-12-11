import { useState } from 'react';
import { pad } from 'left-pad';
import { test } from 'bun:test';
import { run } from 'npm:runner';

export const value = useState ?? pad ?? test ?? run;
