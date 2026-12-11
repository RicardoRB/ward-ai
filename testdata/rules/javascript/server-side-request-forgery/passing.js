export function constant() {
  return fetch('https://api.example.com/status');
}

export function numeric(req) {
  const id = Number(req.query.id);
  return fetch('https://api.example.com/items/' + id);
}

export async function listening(Fastify) {
  const fastify = Fastify({
    rewriteUrl (req) {
      return req.url
    }
  })
  const server = await fastify.listen({ port: 0 })
  return fetch(`${server}/path`)
}

export async function plain(Fastify) {
  const fastify = Fastify({})
  const server = await fastify.listen({ port: 0 })
  return fetch(`${server}/path`)
}

export async function insideCallback(Fastify) {
  const fastify = Fastify({ rewriteUrl: (req) => req.url })
  const server = await fastify.listen({ port: 0 })
  return fetch(`${server}/p`)
}

export async function viaVariable(Fastify) {
  const options = { rewriteUrl (req) { return req.url } }
  const fastify = Fastify(options)
  const server = await fastify.listen({ port: 0 })
  return fetch(`${server}/q`)
}
