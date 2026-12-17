export function classify(kind) {
  switch (kind) {
    case 'a': {
      const base = 1;
      return base;
    }
    default:
      return 0;
  }
}

export function guard(flag) {
  if (flag) {
    console.log('on');
  } else {
    console.log('off');
  }
}

// { nested } in a comment
export const text = '{ nested }';
