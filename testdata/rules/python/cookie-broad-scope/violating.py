from flask import Flask, make_response

app = Flask(__name__)
app.config["SESSION_COOKIE_DOMAIN"] = ".example.com"


def login():
    response = make_response("ok")
    response.set_cookie("sid", "value", domain=".example.com")
    return response
