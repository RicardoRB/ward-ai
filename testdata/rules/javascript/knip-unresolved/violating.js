import { gone } from './gone.js';
const shape = require('../shape');
import { missing } from '@/missing.js';

export const value = gone || shape || missing;
