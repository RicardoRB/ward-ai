import * as math from 'mathjs';
import jexl from 'jexl';

export function calculate(req) {
  return math.evaluate(req.body.formula);
}

export async function rule(req) {
  const text = req.query.rule;
  return jexl.eval(text, { user: 1 });
}
