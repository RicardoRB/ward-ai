const c = async () => {
  return await a();
};
async function d() {
  await c();
}

export async function * items(source: AsyncIterable<number>) {
  yield * source;
}

export const noop = async () => {};
async function empty() {}
const anonymous = async function () {};
