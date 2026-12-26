export function interpolated(db, id) {
  db.query(`SELECT * FROM users WHERE id = ${id}`);
}

export function assigned(db, name) {
  const sql = "SELECT * FROM users WHERE name = '" + name + "'";
  db.query(sql);
}

export function twoSteps(connection, column) {
  const order = ' ORDER BY ' + column;
  const sql = 'SELECT * FROM users' + order;
  connection.execute(sql);
}

export const arrow = (pool, table) => pool.query('DELETE FROM ' + table);

export function multiline(db, name) {
  db.run(`
    update users set name = '${name}'
  `);
}

function clean(data) {
  return data.toString().trim();
}

export function throughHelper(db, token) {
  db.query(`SELECT * FROM users WHERE token = '${clean(token)}'`);
}

export function rawUnsafeConcatenation(prisma, id) {
  return prisma.$queryRawUnsafe('SELECT * FROM users WHERE id = ' + id);
}

export function rawSplice(sql, id) {
  return sql.raw(`SELECT * FROM users WHERE id = ${id}`);
}

export function untaggedBesideTag(db, id, name) {
  const safe = db.sql`SELECT * FROM users WHERE id = ${id}`;
  return db.query(`SELECT * FROM users WHERE name = '${name}'`);
}
