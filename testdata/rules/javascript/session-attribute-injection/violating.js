export function value(req) {
  req.session.role = req.body.role;
}

export function name(req) {
  req.session[req.query.field] = 'x';
}

export function request(request) {
  request.session.theme = request.query.theme;
}

export function koa(ctx) {
  ctx.session.user = ctx.request.body.user;
}

export function setter(request) {
  request.session.set('role', request.body.role);
}
