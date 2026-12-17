import os

import jwt
from cryptography.fernet import Fernet
from flask import Flask

SECRET_KEY = os.environ["SECRET_KEY"]
app = Flask(__name__)
app.secret_key = os.environ["APP_SECRET"]
app.config["SECRET_KEY"] = os.environ.get("SECRET_KEY")


def sign(payload, key):
    return jwt.encode(payload, key, algorithm="HS256")


def cipher():
    return Fernet(os.environ["FERNET_KEY"])
