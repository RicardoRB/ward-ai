from urllib.parse import urlparse
from django.utils.http import url_has_allowed_host_and_scheme
import sys

ALLOWED = ["a.example", "b.example"]
MODES = {"fast": 1, "slow": 2}


def redirect_to(request, url):
    if url_has_allowed_host_and_scheme(url, allowed_hosts=ALLOWED):
        return go(url)
    return go("/")


def redirect_past(request, target):
    if not url_has_allowed_host_and_scheme(target, ALLOWED):
        return go("/")
    return go(target)


def fallback(request, target):
    if not url_has_allowed_host_and_scheme(target, ALLOWED):
        target = "/home"
    return go(target)


def conjunction(request, target, fallbackable):
    if fallbackable and not url_has_allowed_host_and_scheme(target, ALLOWED):
        target = "/home"
    return go(target)


def membership(name):
    if name in ALLOWED:
        use(name)
    if name not in ALLOWED:
        return None
    use(name)
    value = MODES["fast"]
    other = MODES.get("slow")
    use(value, other)


def never(flag):
    if flag:
        sys.exit(1)
    assert False, "never"
    use(flag)
