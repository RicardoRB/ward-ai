import { open } from "other-orm";

const db = open();
await db.delete(users);
