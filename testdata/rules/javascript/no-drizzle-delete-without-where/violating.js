import { drizzle } from "drizzle-orm/node-postgres";

const db = drizzle(client);
await db.delete(users);
await db.delete(users).returning();
