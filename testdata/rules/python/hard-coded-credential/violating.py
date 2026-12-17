import ftplib
import smtplib

import requests
from requests.auth import HTTPBasicAuth


def fetch(url):
    return requests.get(url, auth=HTTPBasicAuth("svc", "s3cr3t-value"))


def tuple_auth(url):
    return requests.get(url, auth=("svc", "s3cr3t-value"))


def mail():
    server = smtplib.SMTP("smtp.example.com")
    server.login("svc", "s3cr3t-value")


def files():
    return ftplib.FTP("ftp.example.com", "svc", "s3cr3t-value")
