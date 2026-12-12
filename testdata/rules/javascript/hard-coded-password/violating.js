import { Pool } from 'pg';

export const pool = new Pool({
  user: 'app',
  password: 'Tr0ub4dor&3',
});

export const admin = {
  adminPassword: "s3cr3t-value",
};
