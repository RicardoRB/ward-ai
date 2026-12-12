from flask import Flask, request
from lxml import etree

app = Flask(__name__)


@app.route("/items")
def items():
    tree = etree.parse("items.xml")
    name = request.args.get("name")
    return tree.xpath("//item[@name=$name]", name=name)


@app.route("/fixed")
def fixed():
    tree = etree.parse("items.xml")
    return tree.xpath("//item")


@app.route("/number")
def number():
    tree = etree.parse("items.xml")
    return tree.xpath("//item[" + str(int(request.args["n"])) + "]")


# tree.xpath("//item[@name='" + request.args["n"] + "']")
NOTE = "tree.xpath('//item[@name=' + request.args['n'] + ']')"
