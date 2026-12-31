
async function run(items: string[], fetchOne: (item: any) => Promise<any>) {
  const out: any[] = [];
  for (const item of items) {
    out.push(await fetchOne(item));
  }
  let i = 0;
  while (i < items.length) {
    await fetchOne(items[i]);
    i += 1;
  }
  for (let j = 0; j < 3; j += 1) {
    const r = await fetchOne(j);
    out.push(r);
  }
  do {
    await fetchOne(0);
  } while (false);
  return out;
}

async function timerNotAwaited(items: any[], send: (item: any) => Promise<void>) {
  for (const item of items) {
    await send(item);
    setTimeout(() => item.done(), 100);
    new Promise(resolve => setTimeout(resolve, 100));
  }
}

async function delayInCallbackOnly(items: any[], send: (item: any) => Promise<void>) {
  for (const item of items) {
    await send(item);
    item.onClose(async () => await new Promise(resolve => setTimeout(resolve, 100)));
  }
}

async function innerNotPaced(pages, load) {
  for (const page of pages) {
    for (const item of page) {
      await load(item);
    }
    await new Promise(resolve => setTimeout(resolve, 100));
  }
}

async function timeLimit(items, client) {
  for (const item of items) {
    await new Promise((resolve, reject) => {
      client.send(item, resolve);
      setTimeout(() => reject(new Error('timeout')), 1000);
    });
    await new Promise(resolve => {
      client.once('reply', resolve);
      setTimeout(resolve, 1000);
    });
  }
}

async function racing(items: any[], send: (item: any) => Promise<void>) {
  for (const item of items) {
    await Promise.race([send(item), new Promise(resolve => setTimeout(resolve, 100))]);
  }
}

async function beforeAndAfter(items: any[], send: (item: any) => Promise<void>) {
  await new Promise(resolve => setTimeout(resolve, 100));
  for (const item of items) {
    await send(item);
  }
  await new Promise(resolve => setTimeout(resolve, 100));
}

function sleep(job: any) {
  return job.hibernate();
}

function snooze(job: any) {
  setTimeout(() => job.cancel(), 100);
  return job.done;
}

const delay = queue.hibernate;

const record = async (job: any) => {
  if (job.late) {
    await new Promise(resolve => setTimeout(resolve, 10));
  }
  await job.save();
};

async function again(job: any): Promise<void> {
  return again(job);
}

class Store {
  private client: any;
  pause() {
    return this.client.pause();
  }

  async run(jobs: any[]) {
    for (const job of jobs) {
      await sleep(job);
    }
    for (const job of jobs) {
      await delay(job);
    }
    for (const job of jobs) {
      await snooze(job);
    }
    for (const job of jobs) {
      await record(job);
    }
    for (const job of jobs) {
      await again(job);
    }
    for (const job of jobs) {
      await this.pause();
    }
    for (const job of jobs) {
      await setTimeout(100);
      await job.wait(100);
    }
  }
}
async function subtests(items, t) {
  for (const item of items) {
    await t.test(item);
  }
}
async function files(paths, store) {
  const source = store.open();
  for (const path of paths) {
    await source.read(path);
  }
}
async function bodies(responses) {
  for (const response of responses) {
    const own = response.body.getReader();
    await own.read();
  }
}
async function readers(list) {
  for (const reader of list) {
    await reader.read();
  }
}
async function given(passed, body) {
  const held = body.getReader();
  while (held) {
    await passed.read();
  }
}
function takes(passed) {
  return passed;
}
async function unpacked(source, other) {
  const { part } = source;
  let swapped = source.getReader();
  swapped = other;
  while (other) {
    await part.read();
    await swapped.read();
  }
}
const partial = source.getReader();
const passed = source.getReader();
