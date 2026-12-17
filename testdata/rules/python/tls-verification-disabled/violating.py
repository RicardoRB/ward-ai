import ssl

import requests
import urllib3


def fetch(url, session):
    requests.get(url, verify=False)
    session.post(url, data={}, verify=False)
    session.verify = False
    context = ssl._create_unverified_context()
    ssl._create_default_https_context = ssl._create_unverified_context
    context.verify_mode = ssl.CERT_NONE
    urllib3.PoolManager(cert_reqs="CERT_NONE")
    urllib3.PoolManager(cert_reqs=ssl.CERT_NONE)
    return context
