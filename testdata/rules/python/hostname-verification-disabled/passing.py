import ssl


def client():
    context = ssl.create_default_context()
    context.check_hostname = True
    return context


# context.check_hostname = False
_quoted = "context.check_hostname = False"
