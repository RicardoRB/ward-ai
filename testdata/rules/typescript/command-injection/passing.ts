import { exec } from 'child_process';
export function handle(req) {
  const cmd = req.query.cmd;
  exec('ls');
}

export function shell(req: any, shelljs: any) {
  const cmd = req.query.cmd;
  shelljs.exec('ls');
  execa('ls');
}

import { spawnSync } from 'child_process';
export function respawn(label: string) {
  const child = spawnSync(process.argv[0], [process.argv[1], label]);
  return child.status;
}
