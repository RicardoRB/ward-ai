export function run(a) {
  if (a > 0) {
    return 1;
  } else if (a < 0) {
    return 2;
  } else {
    return 3;
  }
}

export function safe() {
  try {
    run(1);
  } catch (error) {
    throw error;
  } finally {
    run(2);
  }
}

// }
// else
export const text = '}\nelse {';
