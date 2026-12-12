import re

DIGITS = re.compile("\d+")
found = re.search("a\sb", "a b")
parts = re.split("\n+", "a\n\nb")
