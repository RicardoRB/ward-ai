import ldap
from flask import Flask, request

app = Flask(__name__)


@app.route("/find")
def find():
    conn = ldap.initialize("ldap://directory")
    name = request.args.get("name")
    return conn.search_s("dc=example", ldap.SCOPE_SUBTREE, "(uid=" + name + ")")


@app.route("/other")
def other(connection):
    uid = request.form["uid"]
    return connection.search("dc=example", f"(uid={uid})")
