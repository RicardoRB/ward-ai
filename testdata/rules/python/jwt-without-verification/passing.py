import jwt


def read(token, key):
    first = jwt.decode(token, key, algorithms=["HS256"])
    second = jwt.decode(token, key, algorithms=["RS256"], options={"verify_signature": True})
    header = jwt.get_unverified_header(token)
    return first, second, header


# jwt.decode(token, verify=False)
NOTE = "jwt.decode(token, verify=False)"
