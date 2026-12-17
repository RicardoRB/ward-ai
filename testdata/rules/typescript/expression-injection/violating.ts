import * as math from 'mathjs';
import jexl from 'jexl';

export function calculate(req: any) {
  return math.evaluate(req.body.formula);
}

export async function rule(req: any) {
  const text = req.query.rule;
  return jexl.eval(text, { user: 1 });
}
