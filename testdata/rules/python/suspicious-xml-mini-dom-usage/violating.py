import xml.dom.minidom
import xml.dom.minidom as parser
from xml.dom import minidom as lib
from xml.dom.minidom import parse


def read(path, text):
    one = xml.dom.minidom.parse(path)
    two = parser.parseString(text)
    three = lib.parse(path)
    return one, two, three, parse(path)
