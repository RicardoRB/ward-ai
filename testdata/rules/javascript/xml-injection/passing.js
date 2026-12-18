import xmlbuilder from 'xmlbuilder';
import knex from 'knex';

export function asText(req) {
  return xmlbuilder.create('doc').ele('note').txt(req.body.note).end();
}

export function fixed() {
  return xmlbuilder.create('doc').raw('<fixed/>').end();
}

export function converted(req) {
  return xmlbuilder.create('doc').raw(Number(req.query.id)).end();
}

export function attribute(req) {
  return xmlbuilder.create('doc').ele('note').att('author', req.body.author).end();
}

export function another(req, db) {
  return knex.raw(req.body.fragment);
}

export function unknownBuilder(req, builder) {
  return builder.raw(req.body.fragment);
}
