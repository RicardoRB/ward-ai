declare const task: Promise<number>;
declare function load(): Promise<string>;
declare const request: string;
declare const queue: { pending: Promise<unknown> };

task.catch(() => undefined);
task.catch(() => null);
task.catch(() => void 0);
task.catch(() => false);
task.catch(() => ({}));
task.catch(() => ([]));
task.catch((_) => {});
task.catch((error) => {});
task.catch(function () {
  return;
});
task.catch(() => {
  return null;
});
task.catch((reason: unknown): boolean => false);
load().then((text) => text.length).catch(async () => null);
task?.catch(() => undefined);
fetch(request).catch(() => {});
queue.pending = task.catch(() => {});
void task.catch(() => undefined);
task.catch(() => null).then((value) => value);
task.catch(() => null).finally(() => {});

async function wait(): Promise<void> {
  await task.catch(() => {});
}

// the rejection of the caught promise is seen by nobody
declare const sink: { queue: Promise<unknown> };
declare function begin(): Promise<number>;
declare function other(): Promise<number>;
function differentOne(): Promise<number> {
  const first = begin();
  const second = other();
  sink.queue = first.catch(() => {});
  return second;
}
function onlyCaught(): void {
  const job = begin();
  sink.queue = job.catch(() => undefined);
}
class Holder {
  private job?: Promise<void>;
  open(): void {
    this.job = Promise.resolve();
  }
  close(): void {
    void this.job?.catch(() => {});
  }
}

// the member is assigned from a local that nothing awaits, returns or passes on
class Drifter {
  private active?: Promise<string>;
  cancel(): void {
    void this.active?.catch(() => undefined);
  }
  process(): void {
    const attempt = load();
    this.active = attempt;
  }
}
