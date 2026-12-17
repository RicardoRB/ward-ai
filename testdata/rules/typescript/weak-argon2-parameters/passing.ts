import argon2 from 'argon2';

export async function strong(password: string) {
  return argon2.hash(password, { memoryCost: 65536, timeCost: 3, parallelism: 4 });
}

export async function powerOfTwo(password: string) {
  return argon2.hash(password, { memoryCost: 2 ** 16 });
}

export async function defaults(password: string) {
  return argon2.hash(password);
}
// return argon2.hash(password, { memoryCost: 4096, timeCost: 3 });
const quoted1032 = "return argon2.hash(password, { memoryCost: 4096, timeCost: 3 });";
const templated1032 = `return argon2.hash(password, { memoryCost: 4096, timeCost: 3 });`; // ward #1032
