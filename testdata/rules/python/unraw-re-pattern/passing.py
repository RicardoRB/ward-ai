import re

DIGITS = re.compile(r"\d+")
plain = re.compile("abc")
escaped = re.compile("\\d+")
other = re.sub(r"\s", "", "a b")
note = "re.compile('\d+')"
# re.compile("\d+")
