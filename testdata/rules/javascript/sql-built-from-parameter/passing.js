export function bound(db, id) {
  db.query('SELECT * FROM users WHERE id = $1', [id]);
}

export function constant(db) {
  db.query('SELECT count(*) FROM users');
}

export function converted(db, id) {
  const count = Number(id);
  db.query(`SELECT * FROM users LIMIT ${count}`);
}

export function parsed(db, id) {
  db.query('SELECT * FROM users WHERE id = ' + parseInt(id, 10));
}

export function notADatabase(logger, id) {
  logger.query(`SELECT ${id}`);
}

export function boundText(connection, id) {
  const sql = 'SELECT * FROM users WHERE id = ?';
  connection.execute(sql, [id]);
}

export function handler(req, res, next) {
  res.send('ok');
}

export function unusedParameter(db, id) {
  db.query('SELECT 1');
}

export function passThrough(db, statement) {
  return db.query(statement);
}

export function tagged(sql, id) {
  return sql`SELECT * FROM users WHERE id = ${id}`;
}

export function english(name) {
  return 'Delete ' + name + ' from the list';
}

export function plainText(id) {
  return 'SELECT ' + id;
}

export function constantBuild(db) {
  const table = 'users';
  db.query('SELECT * FROM ' + table);
}

function digest(data) {
  return data.toString().trim();
}

export function calleeOfFixedText(db) {
  db.query(`SELECT * FROM users WHERE token = '${digest('fixed')}'`);
}

export function calleeOfRequest(req, db) {
  db.query(`SELECT * FROM users WHERE token = '${digest(req.query.x)}'`);
}

export function memberTag(db, id) {
  return db.sql`SELECT * FROM users WHERE id = ${id}`;
}

export function clientTag(prisma, id) {
  return prisma.$queryRaw`SELECT * FROM users WHERE id = ${id}`;
}

export function multilineTag(db, id, name) {
  return db.sql`
    SELECT * FROM users
    WHERE id = ${id} AND name = ${name}
  `;
}

function runsSafeQuery(db, id) {
  return db.sql`SELECT * FROM users WHERE id = ${id}`;
}

export function callsSafeQuery(db, id) {
  return runsSafeQuery(db, id);
}
