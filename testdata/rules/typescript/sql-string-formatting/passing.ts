export async function load(db: any, id: number, name: string) {
  await db.query('SELECT * FROM users WHERE id = $1', [id]);
  await db.query(`SELECT * FROM users`);
  await db.execute(`Please select ${name} from the list`);
  await db.query("SELECT * FROM users WHERE id = " + 1);
  await db.query(buildQuery(id));
}

// db.query(`SELECT * FROM users WHERE id = ${id}`);
const quoted1032 = "db.query(`SELECT * FROM users WHERE id = ${id}`);";
const templated1032 = `db.query(\`SELECT * FROM users WHERE id = ${id}\`);`; // ward #1032
