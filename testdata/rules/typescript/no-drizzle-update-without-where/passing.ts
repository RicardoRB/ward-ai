import { drizzle } from "drizzle-orm/node-postgres";

const db = drizzle(client);
await db.update(users).set({ name: "a" }).where(eq(users.id, 1));
await db.update(users).set({ name: "a" }).where(eq(users.id, 1)).returning();
settings.update(key).set(value);
// await db.update(users).set({ name: "a" });
const text = "await db.update(users).set({ name: 'a' })";
