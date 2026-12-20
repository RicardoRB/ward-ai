export function login(res: any) {
  res.cookie('id', '1', { sameSite: 'lax' });
}

export function sessions(session: any) {
  return session({ secret: 'x', cookie: { sameSite: 'strict' } });
}

export function forwarded(res: any, options: any) {
  res.cookie('id', '1', options);
}
// res.cookie('id', '1', { secure: true });
const quoted1032 = "res.cookie('id', '1', { secure: true });";
const templated1032 = `res.cookie('id', '1', { secure: true });`; // ward #1032

// A function of this file that is named like the library call is no cookie session.
function session(options: any) {
  return options;
}
const cookieSession = (options: any) => options;
export const localHelper = session({ name: 'x', keys: ['k'] });
export const localArrow = cookieSession({ name: 'x', keys: ['k'] });
