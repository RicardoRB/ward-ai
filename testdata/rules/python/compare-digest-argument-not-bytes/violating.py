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


def check_annotated_text(token: str, expected: bytes):
    return hmac.compare_digest(token, expected)


def check_secrets(token, expected):
    return secrets.compare_digest(token, expected)


def check_imported(token, expected):
    return compare_digest(token, expected)


def check_assigned_text(request):
    supplied = request.args.get("token")
    return hmac.compare_digest(supplied, b"abc")


def check_attribute_without_call(record, expected):
    return hmac.compare_digest(record.hex, expected)


def check_upper_case_text(token, expected):
    return hmac.compare_digest(token.upper(), expected)


def check_any_of_mixed(token, server, other):
    expected = [server.encode(), other]
    return any(hmac.compare_digest(token.encode(), value) for value in expected)


def check_text_on_one_path(token, header, expected):
    given = token.encode()
    if header:
        given = header
    return hmac.compare_digest(given, expected.encode())


def check_extended_list(token, server, others):
    expected = [server.encode()]
    expected.extend(others)
    return any(hmac.compare_digest(token.encode(), value) for value in expected)


def check_list_parameter(token, expected):
    return any(hmac.compare_digest(token.encode(), value) for value in expected)


def check_rebound_by_loop(token, headers, expected):
    given = token.encode()
    for given in headers:
        pass
    return hmac.compare_digest(given, expected.encode())
