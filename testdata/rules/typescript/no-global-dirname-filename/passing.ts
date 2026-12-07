import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = dirname(fileURLToPath(import.meta.url));
export const assets = join(__dirname, "assets");

export function configPath(__filename: string) {
  return join(__dirname, __filename);
}

export function nested() {
  let __filename = fileURLToPath(import.meta.url);
  return __filename;
}
