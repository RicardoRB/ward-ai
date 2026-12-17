import ldap
from flask import Flask, request
from ldap3.utils.conv import escape_filter_chars

app = Flask(__name__)


@app.route("/find")
def find():
    conn = ldap.initialize("ldap://directory")
    name = escape_filter_chars(request.args.get("name"))
    return conn.search_s("dc=example", ldap.SCOPE_SUBTREE, "(uid=" + name + ")")


@app.route("/fixed")
def fixed(connection):
    return connection.search("dc=example", "(uid=admin)")


@app.route("/words")
def words():
    # conn.search_s(base, scope, "(uid=" + request.args["a"] + ")")
    return "conn.search_s(base, scope, request.args['a'])"
