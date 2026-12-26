export const system = [process.env.NODE_ENV, process.env.HOME, process.env.CI];
export const exposed = [process.env.NEXT_PUBLIC_API, import.meta.env.VITE_MODE, process.env.VERCEL_URL];
export const dynamic = process.env[name];
export const other = config.process.env.UNKNOWN;
export const bare = env.UNKNOWN;
export const noTurboJsonAboveThisFile = process.env.ANY_NAME_AT_ALL;
delete process.env.WRITTEN_ONLY;
process.env.ASSIGNED = "1";
process.env["BRACKET_ASSIGNED"] = "1";
