import { drizzle } from "drizzle-orm/node-postgres";

const db = drizzle(client);
await db.update(users).set({ name: "a" });
await db.update(users).set({ name: "a" }).returning();
