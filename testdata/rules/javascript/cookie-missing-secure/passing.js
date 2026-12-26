export function login(res) {
  res.cookie('id', '1', { secure: true });
}

export function sessions(session) {
  return session({ secret: 'x', cookie: { secure: 'auto' } });
}

export function forwarded(res, options) {
  res.cookie('id', '1', options);
}
// res.cookie('id', '1');
const quoted1032 = "res.cookie('id', '1');";
const templated1032 = `res.cookie('id', '1');`; // ward #1032

// A function of this file that is named like the library call is no cookie session.
function session(options) {
  return options;
}
const cookieSession = (options) => options;
export const localHelper = session({ name: 'x', keys: ['k'] });
export const localArrow = cookieSession({ name: 'x', keys: ['k'] });
