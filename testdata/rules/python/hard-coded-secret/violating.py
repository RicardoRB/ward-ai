import jwt
from cryptography.fernet import Fernet
from flask import Flask

SECRET_KEY = "django-insecure-abc123"
app = Flask(__name__)
app.secret_key = "dev-secret"
app.config["SECRET_KEY"] = "dev-secret"


def sign(payload):
    return jwt.encode(payload, "dev-secret", algorithm="HS256")


def verify(token):
    return jwt.decode(token, key="dev-secret", algorithms=["HS256"])


def cipher():
    return Fernet(b"MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=")
