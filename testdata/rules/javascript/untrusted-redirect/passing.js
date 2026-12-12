export function constant(res) {
  res.redirect('/home');
}

export function numeric(req, res) {
  const page = Number(req.query.page);
  res.redirect('/page/' + page);
}

export function fixedPath(req, res) {
  const id = req.params.id;
  res.redirect('/user/' + id);
  res.redirect(`/user/${id}/edit`);
}
