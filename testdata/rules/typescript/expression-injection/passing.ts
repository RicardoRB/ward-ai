import * as math from 'mathjs';
import jexl from 'jexl';

export function fixed(req: any) {
  return math.evaluate('2 * pi');
}

export async function scoped(req: any) {
  return jexl.eval('user.age > 18', { user: req.body });
}

// math.evaluate(req.body.formula);
const quoted1032 = "math.evaluate(req.body.formula);";
const templated1032 = `math.evaluate(req.body.formula);`; // ward #1032
