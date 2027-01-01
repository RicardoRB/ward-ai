async function main(): Promise<void> {}
main().catch((err) => log(err));

new Promise<void>((resolve) => resolve()).catch(function (error) {
  log(error);
});

Promise.all([main(), main()]).catch(error => log(error));

export function wait(task: Promise<number>, maybe?: Promise<string>, like: PromiseLike<number>) {
  task.then(done, (error) => log(error));
  maybe?.catch((e) => log(e));
  like.then(done, (e) => log(e));
  task.then(done).catch((e) => log(e));
}

import("./plugin").catch((error) => log(error));

class Loader {
  private async load() {
    return 1;
  }
  start() {
    this.load().catch((error) => log(error));
  }
}

const pending = Promise.resolve(1);
pending.catch((reason) => log(reason));
