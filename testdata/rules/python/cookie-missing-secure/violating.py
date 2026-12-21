from flask import Flask, make_response

app = Flask(__name__)


@app.route("/login")
def login():
    response = make_response("ok")
    response.set_cookie("session", "abc")
    return response


@app.route("/explicit")
def explicit():
    response = make_response("ok")
    response.set_cookie("session", "abc", secure=False, httponly=True)
    return response


def remember(request, lifetime):
    response = make_response("ok")
    response.set_cookie("remember", "abc", max_age=3600)  # <-
    response.set_cookie("remember", "abc", expires=lifetime)  # <-
    response.set_cookie("remember", "abc", max_age=lifetime, expires=1)  # <-
    response.set_cookie("remember", "abc")  # <-
    return response
