import { spawn, execSync } from 'node:child_process';
import * as cp from 'node:child_process';

export function run(command: string) {
  return spawn(command, [], {
    shell: true,
  });
}

export function throughVariable(command: string) {
  const options = { cwd: '/tmp', shell: '/bin/bash' };
  return spawn(command, [], options);
}

export function synchronous(command: string) {
  return execSync(command, { encoding: 'utf8', shell: "/bin/sh" });
}

export function qualified(command: string) {
  return cp.execFile(command, { shell: true });
}
