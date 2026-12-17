import jwt
from jose import jwt as jose_jwt


def read(token):
    first = jwt.decode(token, options={"verify_signature": False})
    second = jwt.decode(token, verify=False)
    third = jwt.decode(token, "key", algorithms=["none"])
    fourth = jose_jwt.get_unverified_claims(token)
    return first, second, third, fourth
