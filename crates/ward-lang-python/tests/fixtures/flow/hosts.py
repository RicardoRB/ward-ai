from urllib.parse import urlparse


def same_host(url, expected):
    parsed = urlparse(url)
    return parsed.netloc == expected


def rejects(url, expected):
    parsed = urlparse(url)
    if parsed.hostname != expected:
        return False
    return safe(url)


def through_call(url):
    parsed = urlparse(url)
    return check(parsed)


def nothing(url):
    return None


def either(url, other):
    return url or other
