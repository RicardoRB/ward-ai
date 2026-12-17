import { useState } from 'react';
import { describe } from 'vitest';
import { z } from 'zod';
import { test } from 'bun:test';
import { run } from 'npm:runner';
import { fmt } from 'jsr:@std/fmt';

export const value = useState ?? describe ?? z ?? test ?? run ?? fmt;
