import xml.dom.expatbuilder
import xml.dom.expatbuilder as parser
from xml.dom import expatbuilder as lib
from xml.dom.expatbuilder import parse


def read(path, text):
    one = xml.dom.expatbuilder.parse(path)
    two = parser.parseString(text)
    three = lib.parse(path)
    return one, two, three, parse(path)
