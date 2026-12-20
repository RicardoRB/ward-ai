





























async function g(p: Promise<number>) {
  await p;
}
declare const db: { query<T>(strings: TemplateStringsArray): Promise<T> };
async function h() { await db.query<Array<number>>`SELECT 1`; }
