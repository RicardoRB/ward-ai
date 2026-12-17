import { spawn, execFile } from 'child_process';

export function fixed(req: any) {
  spawn('git', ['log', '--oneline']);
}

export function converted(req: any) {
  const count = Number(req.query.count);
  execFile('head', ['-n', String(count)], () => {});
}

// spawn('git', ['log', req.query.branch]);
const quoted1032 = "spawn('git', ['log', req.query.branch]);";
const templated1032 = `spawn('git', ['log', req.query.branch]);`; // ward #1032
