declare type Color = "red" | "green";
declare type Box<T = unknown> = { value: T };
export declare type Shade = Color | "blue";
export const color: Color = "red";
export const boxed: Box<number> = { value: 1 };
export const shade: Shade = "blue";
