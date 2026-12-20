import requests
import requests as http
from requests import get, post

requests.get(url)
requests.request("GET", url)
http.get(url)
get(url)
post(url, json=body)
requests.get(url, params=query).json()


def through_session():
    session = requests.Session()
    return session.post(url, data=body)


def inside_a_function():
    return requests.delete(url)


def with_a_session():
    with requests.Session() as s:
        return s.get(url)


def with_the_lowercase_constructor():
    with requests.session() as client, open(path) as handle:
        client.post(url, data=handle)


def built_in_place():
    return requests.Session().get(url)


def built_in_place_then_read():
    return requests.session().post(url, json=body).json()
