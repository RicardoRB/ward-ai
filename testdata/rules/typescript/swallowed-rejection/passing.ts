declare const task: Promise<number>;
declare function load(): Promise<string>;
declare function handleError(error: unknown): void;
declare function log(error: unknown): void;
declare function createDefault(): number;
declare const fallback: number;

task.catch(console.error);
task.catch(handleError);
task.catch((error) => console.error(error));
task.catch((error) => {
  throw error;
});
task.catch((error) => {
  log(error);
  return null;
});
task.catch((error) => error);
task.catch((error) => ({ error }));
task.catch(() => fallback);
task.catch(() => createDefault());
task.catch(() => {
  log("failed");
});
task.catch(() => {
  /* the task is optional */
});
task.catch(() => {
  // a cold cache is not an error
});
task.catch(() => undefined, 1);
task.catch();
task.then(() => undefined);
task.finally(() => undefined);
const text = "task.catch(() => undefined)";
const template = `task.catch(() => null)`;
// the call below swallows nothing it should not
class Queue {
  catch(handler: () => void): void {
    handler();
  }
}
