export function run(a: number): number {
  if (a > 0) {
    return 1;
  } else if (a < 0) {
    return 2;
  } else {
    return 3;
  }
}

export function safe(): void {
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

export interface Box {
  value(): number;

  catch(handler: () => void): Box;
}
