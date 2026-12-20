export function show(element, html) {
  element.innerHTML = html;
}

export function write(markup) {
  document.write(markup);
}

export function insert(element, markup) {
  element.insertAdjacentHTML('beforeend', markup);
}

// A guard on another variable proves nothing about the one written.
export function otherGuard(r, s, element) {
  if (typeof s === 'number') {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function otherGuardConditional(r, s, element) {
  const radius = typeof s === 'number' ? r : 12;
  element.innerHTML = '<i>' + radius + '</i>';
}

export function wrongBranch(r, element) {
  if (typeof r === 'number') {
    return;
  }
  element.innerHTML = '<i>' + r + '</i>';
}

export function reassignedInGuard(r, text, element) {
  if (typeof r === 'number') {
    r = text;
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function stringTemplate(name, element) {
  element.innerHTML = `<i>${name}</i>`;
}

export function fromHash(element) {
  element.innerHTML = '<i>' + location.hash + '</i>';
}

export function numberAndString(w, name, element) {
  element.innerHTML = '<i style="width:' + Number(w) + '">' + name + '</i>';
}

// A restored value that was replaced by input, or taken from another element, is reported.
export function restoreReplaced(element, text) {
  let saved = element.innerHTML;
  saved = text;
  element.innerHTML = saved;
}

export function copyOther(element, other) {
  element.innerHTML = other.innerHTML;
}

export function restoreOther(element, other) {
  const saved = other.innerHTML;
  element.innerHTML = saved;
}

export function restoreSecond(element, text) {
  let saved = element.innerHTML;
  if (text) {
    saved = text;
  }
  element.innerHTML = saved;
}

// An exit that guards another variable, a nested exit, a write after the guard, or the global test.
export function earlyOther(r, s, element) {
  if (typeof s !== 'number') return;
  element.innerHTML = '<i>' + r + '</i>';
}

export function earlyNested(r, flag, element) {
  if (flag) {
    if (typeof r !== 'number') return;
  }
  element.innerHTML = '<i>' + r + '</i>';
}

export function earlyThenWrite(r, text, element) {
  if (typeof r !== 'number') return;
  r = text;
  element.innerHTML = '<i>' + r + '</i>';
}

export function earlyWrongSign(r, element) {
  if (typeof r === 'number') return;
  element.innerHTML = '<i>' + r + '</i>';
}

export function earlyWithElse(r, element) {
  if (typeof r !== 'number') element.textContent = 'n/a';
  element.innerHTML = '<i>' + r + '</i>';
}

export function globalFinite(r, element) {
  if (isFinite(r)) {
    element.innerHTML = '<i>' + r + '</i>';
  }
}

export function globalFiniteEarly(r, element) {
  if (!isFinite(r)) return;
  element.innerHTML = '<i>' + r + '</i>';
}

export function finiteOther(r, s, element) {
  if (Number.isFinite(s)) {
    element.innerHTML = '<i>' + r + '</i>';
  }
}
