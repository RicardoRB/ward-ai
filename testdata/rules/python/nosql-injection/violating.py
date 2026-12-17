from flask import Flask, request
from pymongo import MongoClient

app = Flask(__name__)
users = MongoClient().app.users


@app.route("/login", methods=["POST"])
def login():
    body = request.get_json()
    return users.find_one(body)


@app.route("/delete", methods=["POST"])
def delete():
    return users.delete_many({"owner": request.json["owner"]})
