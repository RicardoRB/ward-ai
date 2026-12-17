import { drizzle } from "drizzle-orm/node-postgres";

const db = drizzle(client);
await db.delete(users).where(eq(users.id, 1));
await db.delete(users).where(eq(users.id, 1)).returning();
cache.delete(key);
// await db.delete(users);
const text = "await db.delete(users)";
