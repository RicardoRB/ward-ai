import xml.sax
import xml.sax as parser
from xml import sax as lib
from xml.sax import parse


def read(path, text):
    one = xml.sax.parse(path)
    two = parser.parseString(text)
    three = lib.parse(path)
    return one, two, three, parse(path)
