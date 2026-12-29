import { promisify } from 'node:util';
import { setTimeout as rest } from 'node:timers/promises';

const utils = require('./utils');

export async function promisified(jobs: string[], run: (job: string) => Promise<void>) {
  const sleep = promisify(setTimeout);
  for (const job of jobs) {
    await run(job);
    await sleep(100);
  }
}

export async function members(jobs: string[], run: (job: string) => Promise<void>) {
  const sleep = utils.sleep;
  const delay = require('./time').delay;
  for (const job of jobs) {
    await run(job);
    await sleep(100);
  }
  for (const job of jobs) {
    await run(job);
    await delay(100);
  }
}

export async function modules(jobs: string[], run: (job: string) => Promise<void>) {
  const sleep = require('sleep-promise');
  const delay = require('./delay');
  for (const job of jobs) {
    await run(job);
    await sleep(100);
  }
  for (const job of jobs) {
    await run(job);
    await delay(100);
  }
}

export async function aliased(jobs: string[], run: (job: string) => Promise<void>) {
  const sleep = rest;
  const delay = sleep as (ms: number) => Promise<void>;
  for (const job of jobs) {
    await run(job);
    await delay(100);
  }
}

export async function defaulted(jobs: string[], options: { sleep?: (ms: number) => Promise<void> }) {
  const sleep = options.sleep ?? ((ms: number) => new Promise<void>(resolve => setTimeout(resolve, ms)));
  const delay = options.sleep || rest;
  for (const job of jobs) {
    await fetch(job);
    await sleep(100);
  }
  for (const job of jobs) {
    await fetch(job);
    await delay(100);
  }
}
