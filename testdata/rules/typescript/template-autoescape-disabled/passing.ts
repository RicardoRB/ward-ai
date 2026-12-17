import nunjucks from 'nunjucks';
import Handlebars from 'handlebars';

export const env = nunjucks.configure('views', { autoescape: true });

export const escaped = Handlebars.compile('<p>{{body}}</p>', { noEscape: false });
// nunjucks.configure('views', { autoescape: false });
const quoted1032 = "nunjucks.configure('views', { autoescape: false })";
const templated1032 = `nunjucks.configure('views', { autoescape: false })`; // ward #1032
