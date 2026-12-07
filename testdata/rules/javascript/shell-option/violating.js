import { spawn, execSync } from 'node:child_process';
import * as cp from 'node:child_process';

export function run(command) {
  return spawn(command, [], {
    shell: true,
  });
}

export function throughVariable(command) {
  const options = { cwd: '/tmp', shell: '/bin/bash' };
  return spawn(command, [], options);
}

export function synchronous(command) {
  return execSync(command, { encoding: 'utf8', shell: "/bin/sh" });
}

export function qualified(command) {
  return cp.execFile(command, { shell: true });
}
