import { spawn, execFile } from 'child_process';

export function direct(req) {
  spawn('git', ['log', req.query.branch]);
}

export function viaVariable(req) {
  const target = req.body.target;
  execFile('ping', ['-c', '1', target], () => {});
}
