import { spawn, execFile } from 'child_process';

export function direct(req: any) {
  spawn('git', ['log', req.query.branch]);
}

export function viaVariable(req: any) {
  const target = req.body.target;
  execFile('ping', ['-c', '1', target], () => {});
}
