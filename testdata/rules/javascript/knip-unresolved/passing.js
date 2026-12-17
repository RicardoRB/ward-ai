import { value } from './passing.js';
import { value as self } from '@/passing.js';
import express from 'express';

export const again = value || self || express;

export const own = require('./');
