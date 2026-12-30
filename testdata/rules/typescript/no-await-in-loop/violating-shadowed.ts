export async function ownTimer(items: string[], send: (item: string) => Promise<void>, setTimeout: (done: () => void, ms: number) => void) {
  for (const item of items) {
    await new Promise<void>(resolve => setTimeout(resolve, 100));
    await send(item);
  }
}

export async function boundToOtherValues(job: Job, timers: Timers) {
  const sleep = job.hibernate;
  const delay = timers.create(100);
  for (const step of job.steps) {
    await sleep(step);
    await delay(step);
  }
}
