function f() {
  try {
    return 1;
  } finally {
    return 2;
  }
}

export function otherLabel(queue) {
  outer: for (const item of queue) {
    try {
      queue.push(item);
    } finally {
      inner: for (const other of queue) {
        if (other === item) break outer;
      }
    }
  }
}
