type A = { id: string };
export const o: { [id: A["id"]]: number } = {};
export interface I {
  [key: A["id"]]: string;
  [k: symbol]: number;
}
