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

export function memberTag(db: any, id: any) {
  return db.sql`SELECT * FROM users WHERE id = ${id}`;
}

export function clientTag(prisma: any, id: any) {
  return prisma.$queryRaw`SELECT * FROM users WHERE id = ${id}`;
}

export function multilineTag(db: any, id: any, name: any) {
  return db.sql`
    SELECT * FROM users
    WHERE id = ${id} AND name = ${name}
  `;
}

export function tagInsideCall(db: any, id: any) {
  return db.execute(db.sql`SELECT * FROM users WHERE id = ${id}`);
}

export function updating(tx: any, name: any, id: any) {
  return tx.sql`UPDATE users SET name = ${name} WHERE id = ${id}`;
}

type Row = { id: number };

export function typedTag(db: any, id: any) {
  return db.sql<Row>`SELECT * FROM users WHERE id = ${id}`;
}

export function typedTagTwoArguments(db: any, id: any) {
  return db.sql<Row, number>`SELECT * FROM users WHERE id = ${id}`;
}

export function typedTagMultiline(db: any, id: any) {
  return db.sql<Row>`
    SELECT * FROM users
    WHERE id = ${id}
  `;
}

function runsSafeQuery(db: any, id: any) {
  return db.sql<Row>`SELECT * FROM users WHERE id = ${id}`;
}

export function callsSafeQuery(db: any, id: any) {
  return runsSafeQuery(db, id);
}

export function typedTagArray(db: any, id: any) {
  return db.query<Row[]>`SELECT * FROM users WHERE id = ${id}`;
}

export function typedTagObjectArray(db: any, id: any) {
  return db.query<{ id: string }[]>`SELECT id FROM users WHERE id = ${id}`;
}
