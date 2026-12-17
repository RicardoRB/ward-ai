const { open } = Deno;
export const readConfig = async (path: string) => Deno.readTextFile(path);
export const options: Deno.UpgradeWebSocketOptions = {};
export const opener = open;
