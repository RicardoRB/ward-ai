export function bound(db: any, id: any) {
  db.query('SELECT * FROM users WHERE id = $1', [id]);
}

export function constant(db: any) {
  db.query('SELECT count(*) FROM users');
}

export function converted(db: any, id: any) {
  const count = Number(id);
  db.query(`SELECT * FROM users LIMIT ${count}`);
}

export function parsed(db: any, id: any) {
  db.query('SELECT * FROM users WHERE id = ' + parseInt(id, 10));
}

export function notADatabase(logger: any, id: any) {
  logger.query(`SELECT ${id}`);
}

export function boundText(connection: any, id: any) {
  const sql = 'SELECT * FROM users WHERE id = ?';
  connection.execute(sql, [id]);
}

export function handler(req: any, res: any, next: any) {
  res.send('ok');
}

export function unusedParameter(db: any, id: any) {
  db.query('SELECT 1');
}

export function passThrough(db: any, statement: any) {
  return db.query(statement);
}

export function tagged(sql: any, id: any) {
  return sql`SELECT * FROM users WHERE id = ${id}`;
}

export function english(name: any) {
  return 'Delete ' + name + ' from the list';
}

export function plainText(id: any) {
  return 'SELECT ' + id;
}

export function constantBuild(db: any) {
  const table = 'users';
  db.query('SELECT * FROM ' + table);
}

function digest(data: any) {
  return data.toString().trim();
}

export function callee(db: any) {
  db.query(`SELECT * FROM users WHERE token = '${digest('fixed')}'`);
}

export function calleeOfRequest(req: any, db: any) {
  db.query(`SELECT * FROM users WHERE token = '${digest(req.query.x)}'`);
}
