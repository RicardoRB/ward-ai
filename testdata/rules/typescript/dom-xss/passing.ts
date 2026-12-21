import snarkdown from 'snarkdown';

export function show(element: any, text: any) {
  element.textContent = text;
  element.innerHTML = '<b>fixed</b>';
}

export function write() {
  document.write('<hr>');
}

export function same(element: any, html: any) {
  return element.innerHTML === html;
}

// A message built from constants and numbers holds no markup, whatever the numbers are.
export function progress(loaded: number, total: number, element: any) {
  let message = 'Loaded ';
  if (total) {
    message += (100 * loaded / total).toFixed(0) + '%';
  } else {
    message += (loaded / 1024).toFixed(2) + ' KB';
  }
  element.innerHTML = message;
}

export function count(items: string[], element: any) {
  element.innerHTML = '<b>' + items.length + '</b>';
}

export function product(a: string, b: string, element: any) {
  element.innerHTML = `<i>${a * b}</i>`;
}

export function converted(value: string, element: any) {
  element.innerHTML = Number(value);
}

const HINTS = [
  { text: 'Open the **menu**', fixture: '#menu' },
  { text: `Press ${1 + 1} times`, fixture: '#button' }
];

// The parameter of a private function that every caller feeds from a constant array.
function renderHint(hint: { text: string }, element: any) {
  element.innerHTML = snarkdown(hint.text);
}

export function startTutorial(element: any) {
  for (const hint of HINTS) {
    renderHint(hint, element);
  }
}

// A number holds no markup: by a guard on the value used, by its declared type, or by arithmetic.
export function guardedRadius(r: unknown, element: any) {
  const radius = typeof r === 'number' ? r : 12;
  element.innerHTML = '<svg><circle r="' + radius + '"/></svg>';
}

export function guardedRadiusTemplate(r: unknown, element: any) {
  const radius = typeof r === 'number' ? r : 12;
  element.innerHTML = `<svg><circle r="${radius}"/></svg>`;
}

export function guardedBlock(r: unknown, element: any) {
  if (typeof r === 'number') {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function guardedElse(r: unknown, element: any) {
  if (typeof r !== 'number') {
    element.textContent = 'n/a';
  } else {
    element.outerHTML = `<i>${r}</i>`;
  }
}

export function guardedBoth(r: unknown, flag: boolean, element: any) {
  if (typeof r === 'number' && flag) {
    element.insertAdjacentHTML('beforeend', '<i>' + r + '</i>');
  }
}

export function declaredWidth(w: number, h: bigint, on: boolean, element: any) {
  element.innerHTML = '<rect width="' + w + '" height="' + h + '" on="' + on + '"/>';
}

export function declaredLocal(element: any) {
  let n: number = Math.random();
  n = n * 3;
  element.innerHTML = `<b>${n}</b>`;
}

export function arithmetic(a: any, b: any, element: any) {
  element.innerHTML = '<b>' + (a * 2) + (-b) + (a | 0) + Math.min(a, b) + Number.parseInt(a) + '</b>';
}

export function castToNumber(raw: any, element: any) {
  element.innerHTML = '<b>' + (raw as number) + '</b>';
}

export function viaHelper(w: number, element: any) {
  const scaled = w / 2;
  const shown = scaled + 1;
  element.innerHTML = `<b>${shown}</b>`;
}

// An element that writes back what it held holds nothing new.
export function restore(element: any) {
  const saved = element.innerHTML;
  element.textContent = 'busy';
  element.innerHTML = saved;
}

export function selfAssign(element: any) {
  element.innerHTML = element.innerHTML;
}

export function restoreMember(box: { node: any }) {
  const saved = box.node.innerHTML;
  box.node.textContent = '...';
  box.node.innerHTML = saved;
}

export function restoreOuter(element: any) {
  const saved = element.outerHTML;
  element.outerHTML = saved;
}

// Near variants of the guard: leaving early, and the number tests of `Number`.
export function earlyReturn(r: unknown, element: any) {
  if (typeof r !== 'number') return;
  element.innerHTML = '<i>' + r + '</i>';
}

export function earlyThrow(r: unknown, element: any) {
  if (typeof r !== 'number') {
    throw new Error('number expected');
  }
  element.innerHTML = `<i>${r}</i>`;
}

export function earlyContinue(values: unknown[], element: any) {
  for (const r of values) {
    if (typeof r !== 'number') continue;
    element.innerHTML += '<i>' + r + '</i>';
  }
}

export function earlyBreak(values: unknown[], element: any) {
  for (const r of values) {
    if (typeof r !== 'number') {
      break;
    }
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function earlyCombined(r: unknown, element: any) {
  if (typeof r !== 'number' || r < 0) return;
  element.innerHTML = '<i>' + r + '</i>';
}

export function finiteGuard(r: unknown, element: any) {
  if (Number.isFinite(r)) {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function integerTernary(r: unknown, element: any) {
  const n = Number.isInteger(r) ? r : 0;
  element.innerHTML = '<i>' + n + '</i>';
}

export function safeIntegerAnd(r: unknown, element: any) {
  Number.isSafeInteger(r) && (element.innerHTML = '<i>' + r + '</i>');
}

export function finiteEarlyReturn(r: unknown, element: any) {
  if (!Number.isFinite(r)) return;
  element.innerHTML = '<i>' + r + '</i>';
}

export function orGuard(r: unknown, element: any) {
  typeof r !== 'number' || (element.innerHTML = '<i>' + r + '</i>');
}

export function compoundArithmetic(a: any, element: any) {
  let n = 1;
  n *= a;
  n |= a;
  element.innerHTML = '<b>' + n + '</b>';
}
