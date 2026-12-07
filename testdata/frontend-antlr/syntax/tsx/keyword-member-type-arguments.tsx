export const name = store.get<string>(KEY);
store.set<number>(KEY, 1);
export const shared = Registry.static<Config>();
export const later = tasks.async<Result>(job);
export const listed = streams.of<number>(1, 2);
export const optional = maybe?.get<boolean>(KEY);
export const View = () => {
  const label = store.get<string>(KEY);
  return <span title={cache.get<string>(KEY)}>{label}</span>;
};
export const read = (key: string) => store.get<string>(key);
