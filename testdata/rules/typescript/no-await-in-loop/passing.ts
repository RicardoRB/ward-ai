import { setTimeout as wait, scheduler } from 'node:timers/promises';
import * as timers from 'timers/promises';
import backoff from 'delay';
import pauseFor from 'sleep-promise';
import { sleep } from './time.js';
import { setTimeout } from 'timers';
import * as util from 'node:util';

async function run(items: string[], fetchOne: (item: any) => Promise<any>) {
  const all: any[] = await Promise.all(items.map((item) => fetchOne(item)));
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

async function rateLimited(urls: string[], check: (url: string) => Promise<number>) {
  const results: number[] = [];
  for (const url of urls) {
    results.push(await check(url));
    await new Promise(resolve => setTimeout(resolve, 200));
  }
  return results;
}

async function retryWithBackoff(send: (attempt: number) => Promise<string>): Promise<string | null> {
  for (let attempt = 0; attempt < 5; attempt += 1) {
    try {
      return await send(attempt);
    } catch (error) {
      await new Promise<void>((resolve) => {
        globalThis.setTimeout(() => {
          resolve();
        }, 2 ** attempt);
      });
    }
  }
  return null;
}

async function poll(isReady: () => Promise<boolean>) {
  while (!(await isReady())) {
    await new Promise<void>(function (done) {
      const timer = window.setTimeout(done, 50);
      timer.unref?.();
    });
  }
}

async function pausedThroughRejectingTimer(step: (i: number) => Promise<void>, signal: AbortSignal) {
  for (let i = 0; i < 3; i += 1) {
    await step(i);
    await new Promise((resolve, reject) => {
      setTimeout(() => resolve(i), 10);
      signal.onabort = () => reject(new Error('aborted'));
    });
  }
}

const pause = (ms: number): Promise<void> => new Promise<void>(resolve => setTimeout(resolve, ms));

async function breathe() {
  await pause(10);
}

async function stepAndRest(step: () => Promise<void>) {
  await step();
  return pause(20);
}

async function throughHelpers(items: string[], send: (item: string) => Promise<void>) {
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
  wait(): Promise<void> {
    return new Promise<void>(resolve => setTimeout(resolve, 100));
  }

  later = async (): Promise<void> => {
    await this.wait();
  };

  async run(client: any) {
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

async function injected(items: any[], sleep: (ms: number) => Promise<void>, clock: any, page: any) {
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

async function outerIsPaced(pages: string[][], load: (page: string[]) => Promise<void>) {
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

async function pacedByCondition(sleep: (ms: number) => Promise<void>, read: (i?: number) => Promise<void>) {
  while ((await sleep(5), true)) {
    await read();
  }
  for (let i = 0; i < 3; await sleep(1)) {
    await read(i);
  }
}

const snooze = util.promisify(setTimeout);

async function pacedByImports(jobs: string[], run: (job: string) => Promise<void>) {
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

async function assertedDelays(jobs: string[], run: (job: string) => Promise<void>) {
  for (const job of jobs) {
    await run(job);
    await (new Promise<void>(r => setTimeout(r, 1)) as Promise<void>);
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
