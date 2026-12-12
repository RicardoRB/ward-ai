from flask import Flask, request
from pymongo import MongoClient

app = Flask(__name__)
users = MongoClient().app.users


@app.route("/login", methods=["POST"])
def login():
    body = request.get_json()
    return users.find_one({"name": str(body["name"])})


@app.route("/by-name")
def by_name():
    return users.find_one({"name": request.args["name"]})


@app.route("/text")
def text():
    return "abc".find(request.args["x"])


# users.find_one(request.get_json())
NOTE = "users.find_one(request.get_json())"
