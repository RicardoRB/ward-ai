export async function load(db, id, name) {
  await db.query(`SELECT * FROM users WHERE id = ${id}`);
  await db.execute(`delete from users where name = '${name}'`);
  await db.query("SELECT * FROM users WHERE name = '" + name + "'");
  await db.run(`
    UPDATE users SET name = ${name}
  `);
}
