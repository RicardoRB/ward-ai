"use strict";
a = 1;
f();
new X();
a++;
delete a.b;
void 0;
async function g() { await p; }

export function adjust(holder: {count?: number; agent?: number}, options: {agent?: number | false}) {
  holder.agent = options.agent === false ? 0 : (options.agent as number | undefined) ?? 1;
}

export function cancelAll(jobs: Array<{cancel?: (error: Error) => void}>, error: Error) {
  for (const job of jobs) {
    job.cancel?.(error);
  }
}

export function pick(holder: {agent?: object}, cond: boolean, fallback: object, options: {agent?: object}) {
  holder.agent = cond ? {max: 0} : options.agent as object | undefined ?? fallback;
}

const CASE_U = 1, CASE_R = 2, CASE_D = 3;
export const caseIdentifiers = (h: number, a: number, b: number): number[] => {
  switch (h) {
    case CASE_U:
      return [a, b];
    case CASE_R:
      return [b, a];
    case CASE_D:
      return [b, b];
  }
  return [a, a];
};
declare const builder: {string(): {kind: string}};
builder.string() satisfies {kind: string};
declare function shell(parts: TemplateStringsArray, ...values: unknown[]): Promise<void>;
export async function runAll(files: string[]): Promise<void> {
  for (const file of files) {
    await shell`run ${file}`;
  }
}
builder.string() satisfies Outer.Inner.$Kind;
namespace Strict {
  "use strict";
  export const ready = true;
}
getSet()<number>;
