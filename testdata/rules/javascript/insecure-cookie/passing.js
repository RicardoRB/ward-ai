export function login(res) {
  res.cookie('id', '1', { httpOnly: true, secure: true });
}

export function sessions(session) {
  return session({ secret: 'x', cookie: { secure: true, httpOnly: true } });
}
// res.cookie('id', '1', { httpOnly: false });
const quoted1032 = "res.cookie('id', '1', { httpOnly: false });";
const templated1032 = `res.cookie('id', '1', { httpOnly: false });`; // ward #1032
