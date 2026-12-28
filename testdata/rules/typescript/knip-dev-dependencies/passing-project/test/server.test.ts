import { spawn } from 'node:child_process';

export const server = spawn('start-kit-server', ['--port', '0']);
