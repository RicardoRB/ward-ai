import { loadNames } from './serve';

export async function register() {
  const known = await loadNames();
  known.set('contact', 'page');
}
