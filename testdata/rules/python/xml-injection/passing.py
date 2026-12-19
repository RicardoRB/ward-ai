import xml.etree.ElementTree as ET
from flask import request
from xml.sax.saxutils import escape


def profile():
    name = escape(request.args["name"])
    return ET.fromstring("<user><name>" + name + "</name></user>")


def built():
    user = ET.Element("user")
    ET.SubElement(user, "name").text = request.args["name"]
    return user


def fixed():
    return ET.fromstring("<user/>")
