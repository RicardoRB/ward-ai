import xml.sax.expatreader
from xml.sax import expatreader
from xml.sax.expatreader import create_parser


def build():
    one = xml.sax.expatreader.create_parser()
    two = expatreader.create_parser()
    return one, two, create_parser()
