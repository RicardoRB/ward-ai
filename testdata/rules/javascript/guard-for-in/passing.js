const o = { a: 1 };
for (const key in o) {
  if (Object.hasOwn(o, key)) {
    console.info(key);
  }
}
for (const key in o) if (Object.hasOwn(o, key)) console.info(key);
for (const key of Object.keys(o)) {
  console.info(key);
}
