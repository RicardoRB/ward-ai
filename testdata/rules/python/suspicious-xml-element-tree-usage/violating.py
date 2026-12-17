import xml.etree.ElementTree
import xml.etree.ElementTree as parser
from xml.etree import ElementTree as lib
from xml.etree.ElementTree import parse


def read(path, text):
    one = xml.etree.ElementTree.parse(path)
    two = parser.fromstring(text)
    three = lib.parse(path)
    return one, two, three, parse(path)
