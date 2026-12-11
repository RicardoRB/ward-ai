export async function load(name: string) {
  return import(`./plugins/${name}.ts`);
}
