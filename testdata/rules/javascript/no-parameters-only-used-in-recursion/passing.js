export function countDown(count, label) {
  if (count <= 0) {
    return label;
  }
  return countDown(count - 1, label);
}

export function sum(values, total) {
  if (values.length === 0) {
    return total;
  }
  return sum(values.slice(1), total + values[0]);
}

export function visit(node, visitor) {
  visitor(node);
}

export function pick({ first }, flag) {
  return flag ? first : pick({ first }, flag);
}

// function loop(a) { return loop(a); }
export const text = 'function loop(a) { return loop(a); }';

export async function render(input, depth) {
  const { render } = await import('./other.js');
  return render(input, depth);
}
