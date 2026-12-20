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
