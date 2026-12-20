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

// a value that replaces the failure is a fallback, not a dropped error
task.catch(() => "default");
task.catch(() => 0);
task.catch(() => -1);
task.catch(() => true);

// a schema library whose catch supplies a fallback value
declare const schema: { catch(fallback: () => unknown): { safeParse(input: unknown): unknown } };
schema.catch(() => null).safeParse(undefined);
const name = schema.catch(() => "anonymous");
const wrapped = (makeSchema() as any).catch(() => null).safeParse(undefined);
const parsed = schema.catch(() => undefined).parse;
declare function makeSchema(): unknown;
