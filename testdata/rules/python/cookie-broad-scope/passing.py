from flask import Flask, make_response

app = Flask(__name__)
app.config["SESSION_COOKIE_DOMAIN"] = False
app.config["SESSION_COOKIE_DOMAIN"] = "app.example.com"


def login():
    response = make_response("ok")
    response.set_cookie("sid", "value", httponly=True)
    response.set_cookie("sid", "value", domain="app.example.com")
    return response
