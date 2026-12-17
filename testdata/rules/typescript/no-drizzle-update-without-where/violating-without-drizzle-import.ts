import { open } from "other-orm";

const db = open();
await db.update(users).set({ name: "a" });
