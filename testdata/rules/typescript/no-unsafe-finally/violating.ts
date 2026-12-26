function f() {
  try {
    return 1;
  } finally {
    return 2;
  }
}

export function leave(queue: number[]): void {
  for (const item of queue) {
    try {
      queue.push(item);
    } finally {
      if (item === 0) continue;
      if (item === 1) break;
    }
  }
}

export function labelled(queue: number[]): void {
  outer: for (const item of queue) {
    try {
      queue.push(item);
    } finally {
      for (const inner of queue) {
        if (inner === item) break outer;
      }
    }
  }
}

export function thrown(): void {
  try {
    return;
  } finally {
    for (const item of [1]) {
      if (item) throw new Error('x');
    }
  }
}

export function otherLabel(queue: number[]): void {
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
