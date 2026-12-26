function f() {
  try {
    return 1;
  } finally {
    cleanup();
  }
}
function cleanup() {}

export function drain(queue) {
  try {
    queue.push(1);
  } finally {
    for (const item of queue) {
      if (item === 0) continue;
      if (item === 1) break;
    }
  }
}
