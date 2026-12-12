def sign(jwt, payload):
    return jwt.encode(payload, "dev-secret")
