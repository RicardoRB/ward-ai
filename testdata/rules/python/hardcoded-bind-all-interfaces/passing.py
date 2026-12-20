"localhost"
# "0.0.0.0"
_quoted = '"0.0.0.0"'


def warn_when_public(host):
    if host in ("0.0.0.0", "::"):
        print(host)
    if host == "0.0.0.0":
        print(host)
    if "0.0.0.0" != host:
        print(host)
    if host not in ["0.0.0.0", "127.0.0.1"]:
        print(host)
    return host in {"0.0.0.0"}
