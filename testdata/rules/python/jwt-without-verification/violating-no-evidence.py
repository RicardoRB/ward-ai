def read(jwt, token):
    return jwt.decode(token, verify=False)
