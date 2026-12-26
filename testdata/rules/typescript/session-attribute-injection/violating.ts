export function value(req: any) {
  req.session.role = req.body.role;
}

export function name(req: any) {
  req.session[req.query.field] = 'x';
}

export function request(request: any) {
  request.session.theme = request.query.theme;
}

export function koa(ctx: any) {
  ctx.session.user = ctx.request.body.user;
}

export function setter(request: any) {
  request.session.set('role', request.body.role);
}
