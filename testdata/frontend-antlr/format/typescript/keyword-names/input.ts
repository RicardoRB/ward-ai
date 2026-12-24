export type Columns=[string:string,never?:never];
export interface Field {
      name: string
      in: string
  abstract(): void
}
export type Build = {
      /** one value */
  <A>(a: A): A
      /* every value,
         in order */
  <T>(all: T[]): T[]
}
const small = n < never.length && i < unique.length;
