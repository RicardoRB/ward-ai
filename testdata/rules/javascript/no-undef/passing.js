/* global total */
total = Math.max(1, 2);

export async function loadLater() {
  const lru = (await import('quick-lru')).default;
  const {Readable: readable} = await import('node:stream');
  return [lru, readable, import.meta.url];
}
export const probed = typeof featureFlag === 'undefined' ? null : 1;
function read(open) {
  using handle = open();
  return handle;
}
