const spawn = (command: string) => command;

export const server = spawn('start-kit-server');
export const seeded = spawn('seed-db');
export const migrated = spawn('migrate-db --latest');
