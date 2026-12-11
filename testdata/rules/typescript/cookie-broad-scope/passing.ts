export function login(res: any) {
  res.cookie('id', '1', { domain: 'app.example.com', path: '/app' });
}

export function plain(res: any) {
  res.cookie('id', '1');
}
// res.cookie('id', '1', { domain: '.example.com' });
const quoted1032 = "res.cookie('id', '1', { domain: '.example.com' });";
const templated1032 = `res.cookie('id', '1', { domain: '.example.com' });`; // ward #1032
