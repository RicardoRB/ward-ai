import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const data = require('./data.json');
export const version = require("./package.json").version;
