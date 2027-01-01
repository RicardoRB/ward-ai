const { setTimeout } = require('timers/promises');
const { setTimeout: rest, scheduler } = require('node:timers/promises');
const promises = require('timers/promises');
const settle = require('delay');
const utils = require('./utils');
const { delay } = require('./time');

export async function paced(jobs: string[], run: (job: string) => Promise<void>) {
  for (const job of jobs) {
    await run(job);
    await setTimeout(100);
  }
  for (const job of jobs) {
    await run(job);
    await rest(100);
  }
  for (const job of jobs) {
    await run(job);
    await scheduler.wait(100);
  }
  for (const job of jobs) {
    await run(job);
    await promises.setTimeout(100);
  }
  for (const job of jobs) {
    await run(job);
    await settle(100);
  }
  for (const job of jobs) {
    await run(job);
    await utils.sleep(100);
  }
  for (const job of jobs) {
    await run(job);
    await delay(100);
  }
}
