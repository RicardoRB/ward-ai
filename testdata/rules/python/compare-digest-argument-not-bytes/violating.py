import hashlib
import hmac
import secrets
from hmac import compare_digest


def check_header(request, expected):
    return hmac.compare_digest(request.headers["X-Token"], expected)


def check_literal(token):
    return hmac.compare_digest("secret", token)


def check_encoded_and_parameter(request, key):
    return hmac.compare_digest(request.form["token"].encode(), key)


def check_hex_digest(data, expected):
    digest = hashlib.sha256(data).hexdigest()
    return hmac.compare_digest(digest, expected)


def check_annotated_text(token: str, expected: bytes):
    return hmac.compare_digest(token, expected)


def check_secrets(token, expected):
    return secrets.compare_digest(token, expected)


def check_imported(token, expected):
    return compare_digest(token, expected)


def check_assigned_text(request):
    supplied = request.args.get("token")
    return hmac.compare_digest(supplied, b"abc")
