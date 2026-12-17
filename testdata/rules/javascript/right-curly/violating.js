export function run(a) {
  if (a > 0) {
    return 1;
  }
  else {
    return 2;
  }
}

export function safe() {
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
