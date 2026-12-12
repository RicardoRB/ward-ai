import os
import smtplib

import requests
from requests.auth import HTTPBasicAuth


def fetch(url):
    return requests.get(url, auth=HTTPBasicAuth("svc", os.environ["PASSWORD"]))


def tuple_auth(url, user, password):
    return requests.get(url, auth=(user, password))


def mail():
    server = smtplib.SMTP("smtp.example.com")
    server.login("svc", "changeme")
    server.login("svc", "")
