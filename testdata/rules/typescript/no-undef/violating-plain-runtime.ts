export const folder = Deno.cwd();
export const version = Bun.version;
export const handler = awslambda.streamifyResponse;
