import snarkdown from 'snarkdown';

export function show(element: any, html: any) {
  element.innerHTML = html;
}

export function write(markup: any) {
  document.write(markup);
}

export function insert(element: any, markup: any) {
  element.insertAdjacentHTML('beforeend', markup);
}

// One text that an attacker chose is enough, on one path or after a reassignment.
export function appended(progress: any, element: any) {
  let message = 'Loaded ';
  message += progress.text;
  element.innerHTML = message;
}

export function reassigned(element: any, text: string) {
  let message = 'n: ' + 1;
  message = text;
  element.innerHTML = message;
}

export function onePath(element: any, text: string, flag: boolean) {
  let message = '<b>x</b>';
  if (flag) {
    message = text;
  }
  element.innerHTML = message;
}

export function joined(element: any, name: string) {
  element.innerHTML = '<b>' + name + '</b>';
}

export function converted(element: any, name: string) {
  element.innerHTML = name.toUpperCase();
}

const HINTS = [{ text: 'fixed' }];

// An exported function can be called from anywhere, so its parameter is not program data.
export function exportedRender(hint: { text: string }, element: any) {
  element.innerHTML = snarkdown(hint.text);
}

// A function passed as a value is called from places the file does not show.
function callbackRender(hint: { text: string }) {
  document.body.innerHTML = snarkdown(hint.text);
}
HINTS.forEach(callbackRender);

// One caller that passes request data is enough.
function twoCallers(hint: { text: string }, element: any) {
  element.innerHTML = snarkdown(hint.text);
}
export function fromConstants(element: any) {
  for (const hint of HINTS) {
    twoCallers(hint, element);
  }
}
export function fromRequest(request: any, element: any) {
  twoCallers({ text: request.query.q }, element);
}

// A constant array that code fills with request data is not program data.
const FILLED = [{ text: 'fixed' }];
function filledRender(hint: { text: string }, element: any) {
  element.innerHTML = snarkdown(hint.text);
}
export function fill(request: any) {
  FILLED.push({ text: request.query.q });
}
export function runFilled(element: any) {
  for (const hint of FILLED) {
    filledRender(hint, element);
  }
}

const CHANGED = [{ text: 'fixed' }];
function changedRender(hint: { text: string }, element: any) {
  element.innerHTML = snarkdown(hint.text);
}
export function change(request: any) {
  CHANGED[0].text = request.query.q;
}
export function runChanged(element: any) {
  for (const hint of CHANGED) {
    changedRender(hint, element);
  }
}

// A guard on another variable proves nothing about the one written.
export function otherGuard(r: unknown, s: unknown, element: any) {
  if (typeof s === 'number') {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function otherGuardConditional(r: unknown, s: unknown, element: any) {
  const radius = typeof s === 'number' ? r : 12;
  element.innerHTML = '<i>' + radius + '</i>';
}

export function wrongBranch(r: unknown, element: any) {
  if (typeof r === 'number') {
    return;
  }
  element.innerHTML = '<i>' + r + '</i>';
}

export function reassignedInGuard(r: unknown, text: string, element: any) {
  if (typeof r === 'number') {
    r = text;
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function unionType(v: number | string, element: any) {
  element.innerHTML = '<i>' + v + '</i>';
}

export function anyType(w: any, element: any) {
  element.innerHTML = '<i>' + w + '</i>';
}

export function stringTemplate(name: string, element: any) {
  element.innerHTML = `<i>${name}</i>`;
}

export function fromHash(element: any) {
  element.innerHTML = '<i>' + location.hash + '</i>';
}

export function numberAndString(w: number, name: string, element: any) {
  element.innerHTML = '<i style="width:' + w + '">' + name + '</i>';
}

// A restored value that was replaced by input, or taken from another element, is reported.
export function restoreReplaced(element: any, text: string) {
  let saved = element.innerHTML;
  saved = text;
  element.innerHTML = saved;
}

export function copyOther(element: any, other: any) {
  element.innerHTML = other.innerHTML;
}

export function restoreOther(element: any, other: any) {
  const saved = other.innerHTML;
  element.innerHTML = saved;
}

export function restoreSecond(element: any, text: string) {
  let saved = element.innerHTML;
  if (text) {
    saved = text;
  }
  element.innerHTML = saved;
}

// An exit that guards another variable, a nested exit, a write after the guard, or the global test.
export function earlyOther(r: unknown, s: unknown, element: any) {
  if (typeof s !== 'number') return;
  element.innerHTML = '<i>' + r + '</i>';
}

export function earlyNested(r: unknown, flag: boolean, element: any) {
  if (flag) {
    if (typeof r !== 'number') return;
  }
  element.innerHTML = '<i>' + r + '</i>';
}

export function earlyThenWrite(r: unknown, text: string, element: any) {
  if (typeof r !== 'number') return;
  r = text;
  element.innerHTML = '<i>' + r + '</i>';
}

export function earlyWrongSign(r: unknown, element: any) {
  if (typeof r === 'number') return;
  element.innerHTML = '<i>' + r + '</i>';
}

export function earlyWithElse(r: unknown, element: any) {
  if (typeof r !== 'number') element.textContent = 'n/a';
  element.innerHTML = '<i>' + r + '</i>';
}

export function globalFinite(r: unknown, element: any) {
  if (isFinite(r)) {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function globalFiniteEarly(r: unknown, element: any) {
  if (!isFinite(r)) return;
  element.innerHTML = '<i>' + r + '</i>';
}

export function finiteOther(r: unknown, s: unknown, element: any) {
  if (Number.isFinite(s)) {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

// The other side of an operator that does not prove the name numeric where it is read.
export function thenOfNegatedGuard(r: unknown, element: any) {
  if (typeof r !== 'number') {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function orWrongSide(r: unknown, element: any) {
  typeof r === 'number' || (element.innerHTML = '<i>' + r + '</i>');
}

export function plusNegatedTest(r: unknown, element: any) {
  element.innerHTML = (typeof r !== 'number') + r;
}

export function plusAffirmedTest(r: unknown, element: any) {
  element.innerHTML = (typeof r === 'number') + r;
}

export function thenOfNegatedTernary(r: unknown, element: any) {
  const radius = typeof r !== 'number' ? r : 12;
  element.innerHTML = '<i>' + radius + '</i>';
}

export function andWithoutProof(r: unknown, element: any) {
  element.innerHTML = '<i>' + ('x' && r) + '</i>';
}

export function orWithoutProof(r: unknown, element: any) {
  element.innerHTML = '<i>' + ('x' || r) + '</i>';
}

export function elseOfConjunction(r: unknown, flag: boolean, element: any) {
  if (typeof r === 'number' && flag) {
    element.textContent = 'n/a';
  } else {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function thenOfDisjunction(r: unknown, flag: boolean, element: any) {
  if (typeof r !== 'number' || flag) {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function earlyOrdering(r: unknown, element: any) {
  if (typeof r < 'number') return;
  element.innerHTML = '<i>' + r + '</i>';
}

export function typeofAgainstVariable(r: unknown, kind: string, element: any) {
  if (typeof r === kind) {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function typeofAgainstLongName(r: unknown, xnumberx: string, element: any) {
  if (typeof r === xnumberx) {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function stringOnTheLeftOfTheName(r: unknown, element: any) {
  if ('number' === r) {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function castToString(raw: any, element: any) {
  element.innerHTML = '<b>' + (raw as string) + '</b>';
}
