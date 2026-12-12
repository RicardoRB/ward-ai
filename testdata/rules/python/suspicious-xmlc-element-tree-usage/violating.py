import xml.etree.cElementTree
import xml.etree.cElementTree as parser
from xml.etree import cElementTree as lib
from xml.etree.cElementTree import parse


def read(path, text):
    one = xml.etree.cElementTree.parse(path)
    two = parser.fromstring(text)
    three = lib.parse(path)
    return one, two, three, parse(path)
