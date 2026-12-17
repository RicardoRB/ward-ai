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
