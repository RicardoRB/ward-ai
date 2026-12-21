




task.catch(() => undefined);
task.catch(() => null);
task.catch(() => void 0);
task.catch(() => false);
task.catch(() => ({}));
task.catch(() => ([]));
task.catch((_) => {});
task.catch((error) => {});
task.catch(function () {
  return;
});
task.catch(() => {
  return null;
});
task.catch((reason) => false);
load().then((text) => text.length).catch(async () => null);
task?.catch(() => undefined);
fetch(request).catch(() => {});
queue.pending = task.catch(() => {});
void task.catch(() => undefined);
task.catch(() => null).then((value) => value);
task.catch(() => null).finally(() => {});

async function wait() {
  await task.catch(() => {});
}

// the rejection of the caught promise is seen by nobody
function differentOne() {
  const first = begin();
  const second = other();
  sink.queue = first.catch(() => {});
  return second;
}
function onlyCaught() {
  const job = begin();
  sink.queue = job.catch(() => undefined);
}
class Holder {
  open() {
    this.job = Promise.resolve();
  }
  close() {
    void this.job?.catch(() => {});
  }
}

// the member is assigned from a local that nothing awaits, returns or passes on
class Drifter {
  cancel() {
    void this.active?.catch(() => undefined);
  }
  process() {
    const attempt = load();
    this.active = attempt;
  }
}
