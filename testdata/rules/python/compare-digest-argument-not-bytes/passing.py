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


def check_hex_digest(data, expected):
    digest = hashlib.sha256(data).hexdigest()
    return hmac.compare_digest(digest, expected)


class SignedValue:
    def matches(self, supplied, secret_key):
        _, stored_hash = self.stored.split(".", maxsplit=1)
        mac = hmac.digest(secret_key.encode(), supplied.encode(), "sha256")
        return hmac.compare_digest(mac.hex(), stored_hash)


def check_both_hexdigests(first, second):
    return hmac.compare_digest(hashlib.sha256(first).hexdigest(), hashlib.sha256(second).hexdigest())


def check_hex_on_the_right(expected, data):
    return hmac.compare_digest(expected, data.hex())


def check_hex_on_an_attribute_chain(self, data, expected):
    return hmac.compare_digest(self.signer.digest(data).hex(), expected)


def check_any_of_listed(token, server, header):
    given = token.encode("utf-8")
    expected = [server.encode("utf-8")]
    if header:
        given = token.encode("latin-1")
    return any(hmac.compare_digest(given, value) for value in expected)


def check_loop_over_display(token, first, second):
    for value in (first.encode(), second.encode()):
        if hmac.compare_digest(token.encode(), value):
            return True
    return False


def check_appended_and_comprehended(token, servers, extra):
    expected = [server.encode() for server in servers]
    expected.append(extra.encode())
    return [hmac.compare_digest(token.encode(), value) for value in expected]
