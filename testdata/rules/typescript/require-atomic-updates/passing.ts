let result = 0;

async function first() {
  result = (await something()) + result;
}

async function second() {
  const next = compute(await other());
  result += next;
}

async function third() {
  if (!result) {
    const next = await initialize();
    if (!result) {
      result = next;
    }
  }
}

async function fourth() {
  let local = 0;
  local += await something();
  return local;
}

function* fifth() {
  result = (yield) + result;
}

async function sixth(obj: { done: boolean; value?: number }) {
  if (!obj.done) {
    const next = await load();
    if (!obj.done) {
      obj.value = next;
    }
  }
}

async function seventh(flag) {
  if (flag) {
    console.log(result);
  } else {
    await pause();
    result = 1;
  }
}

async function eighth() {
  if (!result) {
    await settle();
    return;
  }
  result = 2;
}

async function ninth() {
  await pause();
  result = 3;
}

async function tenth(run: () => Promise<void>) {
  const saved = result;
  try {
    await run();
  } finally {
    result = saved;
  }
}
