from flask import Flask, make_response

app = Flask(__name__)


@app.route("/login")
def login():
    response = make_response("ok")
    response.set_cookie("session", "abc", secure=True, httponly=True)
    return response


@app.route("/none")
def none():
    response = make_response("ok")
    response.set_cookie("session", "abc", samesite=None)
    return response
