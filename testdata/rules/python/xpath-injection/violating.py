from flask import Flask, request
from lxml import etree

app = Flask(__name__)


@app.route("/items")
def items():
    tree = etree.parse("items.xml")
    name = request.args.get("name")
    return tree.xpath("//item[@name='" + name + "']")


@app.route("/compiled")
def compiled():
    query = request.form["q"]
    return etree.XPath(query)
