export function show(element, text) {
  element.textContent = text;
  element.innerHTML = '<b>fixed</b>';
}

export function write() {
  document.write('<hr>');
}

export function same(element, html) {
  return element.innerHTML === html;
}

// A number holds no markup: by a guard on the value used, or by arithmetic.
export function guardedRadius(r, element) {
  const radius = typeof r === 'number' ? r : 12;
  element.innerHTML = '<svg><circle r="' + radius + '"/></svg>';
}

export function guardedRadiusTemplate(r, element) {
  const radius = typeof r === 'number' ? r : 12;
  element.innerHTML = `<svg><circle r="${radius}"/></svg>`;
}

export function guardedBlock(r, element) {
  if (typeof r === 'number') {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function guardedElse(r, element) {
  if (typeof r !== 'number') {
    element.textContent = 'n/a';
  } else {
    element.outerHTML = `<i>${r}</i>`;
  }
}

export function guardedBoth(r, flag, element) {
  if (typeof r === 'number' && flag) {
    element.insertAdjacentHTML('beforeend', '<i>' + r + '</i>');
  }
}

export function arithmetic(a, b, element) {
  element.innerHTML = '<b>' + (a * 2) + (-b) + (a | 0) + Math.min(a, b) + Number.parseInt(a) + '</b>';
}

export function viaHelper(w, element) {
  const scaled = Number(w) / 2;
  const shown = scaled + 1;
  element.innerHTML = `<b>${shown}</b>`;
}

// An element that writes back what it held holds nothing new.
export function restore(element) {
  const saved = element.innerHTML;
  element.textContent = 'busy';
  element.innerHTML = saved;
}

export function selfAssign(element) {
  element.innerHTML = element.innerHTML;
}

export function restoreMember(box) {
  const saved = box.node.innerHTML;
  box.node.textContent = '...';
  box.node.innerHTML = saved;
}

// Near variants of the guard: leaving early, and the number tests of `Number`.
export function earlyReturn(r, element) {
  if (typeof r !== 'number') return;
  element.innerHTML = '<i>' + r + '</i>';
}

export function earlyThrow(r, element) {
  if (typeof r !== 'number') {
    throw new Error('number expected');
  }
  element.innerHTML = `<i>${r}</i>`;
}

export function earlyContinue(values, element) {
  for (const r of values) {
    if (typeof r !== 'number') continue;
    element.innerHTML += '<i>' + r + '</i>';
  }
}

export function earlyBreak(values, element) {
  for (const r of values) {
    if (typeof r !== 'number') {
      break;
    }
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function earlyCombined(r, element) {
  if (typeof r !== 'number' || r < 0) return;
  element.innerHTML = '<i>' + r + '</i>';
}

export function finiteGuard(r, element) {
  if (Number.isFinite(r)) {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function integerTernary(r, element) {
  const n = Number.isInteger(r) ? r : 0;
  element.innerHTML = '<i>' + n + '</i>';
}

export function safeIntegerAnd(r, element) {
  Number.isSafeInteger(r) && (element.innerHTML = '<i>' + r + '</i>');
}

export function finiteEarlyReturn(r, element) {
  if (!Number.isFinite(r)) return;
  element.innerHTML = '<i>' + r + '</i>';
}

export function orGuard(r, element) {
  typeof r !== 'number' || (element.innerHTML = '<i>' + r + '</i>');
}

export function compoundArithmetic(a, element) {
  let n = 1;
  n *= a;
  n |= a;
  element.innerHTML = '<b>' + n + '</b>';
}
