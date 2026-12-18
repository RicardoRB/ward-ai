import xml.etree.ElementTree as ET
from flask import request
from xml.dom import minidom


def profile():
    name = request.args["name"]
    return ET.fromstring("<user><name>" + name + "</name></user>")


def note():
    return minidom.parseString(request.form["xml"])
