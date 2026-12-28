import { execSync, spawn } from 'node:child_process';

export const server = spawn('start-kit-server', ['--port', '0']);
export const seeded = spawn('seed-db', []);
export const migrated = execSync('migrate-db --latest');
