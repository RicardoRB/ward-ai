export function run(a: number): number {
  if (a > 0) {
    return 1;
  }
  else {
    return 2;
  }
}

export function safe(): void {
  try {
    run(1);
  }
  catch (error) {
    throw error;
  }
  finally {
    run(2);
  }
}
