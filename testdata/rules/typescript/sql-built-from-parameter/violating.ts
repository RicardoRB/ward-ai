export function interpolated(db: any, id: any) {
  db.query(`SELECT * FROM users WHERE id = ${id}`);
}

export function assigned(db: any, name: any) {
  const sql = "SELECT * FROM users WHERE name = '" + name + "'";
  db.query(sql);
}

export function twoSteps(connection: any, column: any) {
  const order = ' ORDER BY ' + column;
  const sql = 'SELECT * FROM users' + order;
  connection.execute(sql);
}

export const arrow = (pool: any, table: any) => pool.query('DELETE FROM ' + table);

export function multiline(db: any, name: any) {
  db.run(`
    update users set name = '${name}'
  `);
}

function clean(data: any) {
  return data.toString().trim();
}

export function throughHelper(db: any, token: any) {
  db.query(`SELECT * FROM users WHERE token = '${clean(token)}'`);
}
