function f() {
  try {
    return 1;
  } finally {
    cleanup();
  }
}
function cleanup() {}

export async function stop(server: {close(callback: (error?: Error) => void): void}) {
  try {
    await Promise.resolve();
  } finally {
    await new Promise<void>((resolve, reject) => {
      server.close(error => {
        if (error) {
          reject(error);
          return;
        }

        resolve();
      });
    });
  }
}

export function drain(queue: number[]): void {
  try {
    queue.push(1);
  } finally {
    for (const item of queue) {
      if (item === 0) continue;
      if (item === 1) break;
    }
    while (queue.length > 0) {
      queue.pop();
      if (queue.length === 3) continue;
    }
    switch (queue.length) {
      case 1:
        break;
      default:
        break;
    }
    outer: for (const item of queue) {
      for (const inner of queue) {
        if (inner === item) continue outer;
      }
    }
  }
}
