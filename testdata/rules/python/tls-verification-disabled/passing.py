import ssl

import requests


def fetch(url, session, bundle):
    requests.get(url, verify=True)
    requests.get(url, verify=bundle)
    session.verify = bundle
    context = ssl.create_default_context()
    context.verify_mode = ssl.CERT_REQUIRED
    return context


# requests.get(url, verify=False)
_quoted = "requests.get(url, verify=False)"
_other = "session.verify = False"
