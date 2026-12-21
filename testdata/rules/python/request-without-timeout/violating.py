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
