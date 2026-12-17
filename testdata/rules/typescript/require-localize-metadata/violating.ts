export const greeting = $localize`Welcome back`;

export function farewell(name: string): string {
  return $localize`Goodbye ${name}`;
}

export const empty = $localize`${greeting} again`;
