import hashlib
import hmac
import secrets


def check_literals():
    return hmac.compare_digest(b"secret", b"secret")


def check_encoded(token, expected):
    return hmac.compare_digest(token.encode("utf-8"), expected.encode("utf-8"))


def check_digests(data, other):
    return hmac.compare_digest(hashlib.sha256(data).digest(), hmac.new(b"k", other, "sha256").digest())


def check_converted(token, expected):
    return hmac.compare_digest(bytes(token), bytearray(expected))


def check_annotated(token: bytes, expected: bytes):
    return hmac.compare_digest(token, expected)


def check_assigned(token):
    supplied = token.encode()
    stored = b"abc"
    return secrets.compare_digest(supplied, stored)


def check_chained_assignment(token):
    first = token.encode()
    second = first
    return hmac.compare_digest(first, second)


class Vault:
    def compare_digest(self, left, right):
        return left == right

    def check(self, token, expected):
        return self.compare_digest(token, expected)


def other_function(token, expected):
    return compare_digest(token, expected)


def keyword_form(token, expected):
    return hmac.compare_digest(a=token, b=expected)


def one_argument(token):
    return hmac.compare_digest(token)
