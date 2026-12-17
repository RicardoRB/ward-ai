import nunjucks from 'nunjucks';
import Handlebars from 'handlebars';

export const env = nunjucks.configure('views', { autoescape: false });

export const raw = Handlebars.compile('<p>{{body}}</p>', { noEscape: true });
