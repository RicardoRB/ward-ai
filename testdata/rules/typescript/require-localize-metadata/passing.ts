export const greeting = $localize`:Greeting on the home page:Welcome back`;

export function farewell(name: string): string {
  return $localize`:@@farewell:Goodbye ${name}`;
}

export function shadowed($localize: (parts: TemplateStringsArray) => string): string {
  return $localize`Local helper`;
}

// $localize`Welcome back` written in a comment
export const text = '$localize`Welcome back`';
export const plain = `Welcome back`;
