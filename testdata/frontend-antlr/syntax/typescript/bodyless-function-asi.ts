export function solo(tag: any): any
export declare function second(tag: any): void

declare module "lib" {
  export function make(tag: any, ...children: any[]): any
  export function other(): any;
  function third(): void
}

declare namespace Shapes {
  function area(side: number): number
  function perimeter(side: number): number
}

function overload(a: string): string
function overload(a: number): number
function overload(a: any): any {
  return a;
}

function braceOnNextLine(a: string): string
{
  return a;
}
