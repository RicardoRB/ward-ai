let result = 0;

async function foo() {
  result += await something();
}

async function bar() {
  result = result + (await something());
}

async function baz() {
  result = result + compute(await other());
}

async function qux() {
  if (!result) {
    result = await initialize();
  }
}

function* generator() {
  result += yield;
}

async function props(obj: { done: boolean; value?: number }) {
  if (!obj.done) {
    obj.value = await load();
  }
}
