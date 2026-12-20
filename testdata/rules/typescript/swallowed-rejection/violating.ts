declare const task: Promise<number>;
declare function load(): Promise<string>;

task.catch(() => undefined);
task.catch(() => null);
task.catch(() => void 0);
task.catch(() => false);
task.catch(() => 0);
task.catch(() => -1);
task.catch(() => "");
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
task.catch((reason: unknown): number => 0);
load().then((text) => text.length).catch(async () => null);
task?.catch(() => undefined);
