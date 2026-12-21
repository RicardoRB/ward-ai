import { useState } from 'react';
import { describe } from 'vitest';
import { b } from '@/lib/b.js';
import { config } from '@config';
import { agent } from '$lib/agent.js';
import { page } from '$app/stores';
import { env } from '$env/dynamic/private';
import { Card } from '$components/Card.svelte';
import { fmt } from '@utils/format/date.js';
import { value } from './passing.js';
export { more } from '$lib/more.js';
export const lazy = () => import('$app/navigation');

export const again = value || useState || describe || b || config || agent || page || env || Card || fmt;
