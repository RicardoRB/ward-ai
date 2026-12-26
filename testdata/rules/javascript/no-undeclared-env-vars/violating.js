export const declared = [process.env.API_URL, process.env.DB_HOST, process.env.TOKEN];
export const hidden = process.env.SECRET_KEY;
export const quoted = process.env['OTHER'];
export const meta = import.meta.env.BUILD_ID;
export const deno = Deno.env.get('DENO_ONLY');
process.env.WRITTEN_FIRST = "1";
export const stillRead = process.env.AFTER_WRITE;
