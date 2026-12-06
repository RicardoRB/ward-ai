import { loadNames } from './serve';

export async function register(req) {
  const known = await loadNames();
  known.set(req.body.name, 'page');
}
