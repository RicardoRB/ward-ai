import { setTimeout as wait, scheduler } from 'node:timers/promises';
import * as timers from 'timers/promises';
import backoff from 'delay';
import pauseFor from 'sleep-promise';
import { sleep } from './time.js';
import { setTimeout } from 'timers';
import * as util from 'node:util';

const { setTimeout: rest } = require('node:timers/promises');
const promises = require('timers/promises');
const settle = require('delay');
const utils = require('./utils');
const { delay } = require('./time');

async function run(items, fetchOne) {
  const all = await Promise.all(items.map((item) => fetchOne(item)));
  for await (const chunk of items) {
    all.push(chunk);
  }
  for (const item of await fetchOne(items)) {
    all.push(item);
  }
  for (let j = await fetchOne(0); j < 3; j += 1) {
    all.push(j);
  }
  for (const item of items) {
    const later = async () => await fetchOne(item);
    all.push(later);
  }
  // for (const x of y) { await z; }
  const text = 'while (true) { await nope(); }';
  return [all, text];
}

async function rateLimited(urls, check) {
  const results = [];
  for (const url of urls) {
    results.push(await check(url));
    await new Promise(resolve => setTimeout(resolve, 200));
  }
  return results;
}

async function retryWithBackoff(send) {
  for (let attempt = 0; attempt < 5; attempt += 1) {
    try {
      return await send(attempt);
    } catch (error) {
      await new Promise((resolve) => {
        globalThis.setTimeout(() => {
          resolve();
        }, 2 ** attempt);
      });
    }
  }
  return null;
}

async function poll(isReady) {
  while (!(await isReady())) {
    await new Promise(function (done) {
      const timer = window.setTimeout(done, 50);
      timer.unref?.();
    });
  }
}

async function pausedThroughRejectingTimer(step, signal) {
  for (let i = 0; i < 3; i += 1) {
    await step(i);
    await new Promise((resolve, reject) => {
      setTimeout(() => resolve(i), 10);
      signal.onabort = () => reject(new Error('aborted'));
    });
  }
}

const pause = ms => new Promise(resolve => setTimeout(resolve, ms));

async function breathe() {
  await pause(10);
}

async function stepAndRest(step) {
  await step();
  return pause(20);
}

async function throughHelpers(items, send) {
  for (const item of items) {
    await send(item);
    await breathe();
  }
  for (const item of items) {
    await stepAndRest(() => send(item));
  }
  for (const item of items) {
    await send(item);
    const nap = pause(5);
    await nap;
  }
}

class Poller {
  wait() {
    return new Promise(resolve => setTimeout(resolve, 100));
  }

  later = async () => {
    await this.wait();
  };

  async run(client) {
    while (client.open) {
      await client.read();
      await this.later();
    }
    while (client.open) {
      await client.read();
      await this.sleep(10);
    }
  }
}

async function injected(items, sleep, clock, page) {
  for (const item of items) {
    await item.send();
    await sleep(100);
  }
  for (const item of items) {
    await item.send();
    await clock.delay(100);
  }
  for (const item of items) {
    await item.click();
    await page.waitForTimeout(300);
  }
  for (const item of items) {
    await Promise.all([item.send(), sleep(100)]);
  }
  for (const item of items) {
    await Promise.allSettled([item.send(), new Promise(r => setTimeout(r, 100))]);
  }
}

async function outerIsPaced(pages, load) {
  for (const page of pages) {
    await load(page);
    await new Promise(resolve => setTimeout(resolve, 500));
  }
  for (const page of pages) {
    await load(page);
    for (let i = 0; i < 2; i += 1) {
      await new Promise(resolve => setTimeout(resolve, 5));
    }
  }
}

async function pacedByCondition(sleep, read) {
  while ((await sleep(5), true)) {
    await read();
  }
  for (let i = 0; i < 3; await sleep(1)) {
    await read(i);
  }
}

const snooze = util.promisify(setTimeout);

async function pacedByImports(jobs, run) {
  for (const job of jobs) {
    await run(job);
    await wait(100);
  }
  for (const job of jobs) {
    await run(job);
    await scheduler.wait(100);
  }
  for (const job of jobs) {
    await run(job);
    await timers.setTimeout(100);
  }
  for (const job of jobs) {
    await run(job);
    await timers.scheduler.wait(100);
  }
  for (const job of jobs) {
    await run(job);
    await backoff(100);
  }
  for (const job of jobs) {
    await run(job);
    await pauseFor(100);
  }
  for (const job of jobs) {
    await run(job);
    await sleep(100);
  }
  for (const job of jobs) {
    await run(job);
    await snooze(100);
  }
  for (const job of jobs) {
    await run(job);
    await new Promise(resolve => setTimeout(resolve, 100));
  }
}

async function pacedByRequires(jobs, run) {
  for (const job of jobs) {
    await run(job);
    await rest(100);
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
import test from 'node:test';
test('cases', async (t) => {
  for (const item of [1, 2]) {
    await t.test(`case ${item}`, async () => {});
  }
});
async function chunks(body) {
  const reader = body.getReader();
  while (true) {
    const { done, value } = await reader.read();
    if (done) {
      return value;
    }
  }
}
async function lines(sources) {
  for (const source of sources) {
    let cursor;
    cursor = source.getReader();
    let more = true;
    while (more) {
      const { done } = await cursor.read();
      more = !done;
    }
  }
}
