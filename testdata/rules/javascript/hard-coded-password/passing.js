import { Pool } from 'pg';

export const pool = new Pool({
  user: 'app',
  password: process.env.DB_PASSWORD,
});

export const labels = {
  password: 'Password',
  passwd: 'Enter your password',
  pwd: '',
  adminPassword: '******',
};

// password: 'Tr0ub4dor&3',
const quoted1032 = "password: 'Tr0ub4dor&3',";
const templated1032 = `password: 'Tr0ub4dor&3',`; // ward #1032
