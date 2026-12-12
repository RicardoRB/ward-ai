export function classify(kind: string): number {
  switch (kind) {
    case 'a': {
      const base = 1;
      return base;
    }
    default:
      return 0;
  }
}

export function guard(flag: boolean): void {
  if (flag) {
    console.log('on');
  } else {
    console.log('off');
  }
  try {
    classify('a');
  } finally {
    console.log('done');
  }
}

// { nested } in a comment
const text = '{ nested }';
export { text };
