import xml.dom.pulldom
import xml.dom.pulldom as parser
from xml.dom import pulldom as lib
from xml.dom.pulldom import parse


def read(path, text):
    one = xml.dom.pulldom.parse(path)
    two = parser.parseString(text)
    three = lib.parse(path)
    return one, two, three, parse(path)
