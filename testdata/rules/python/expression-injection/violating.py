import numexpr
from flask import request
from sympy import parse_expr, sympify


def solve():
    return sympify(request.args["formula"])


def convert():
    text = request.form["expr"]
    return parse_expr(text)


def table():
    return numexpr.evaluate(request.args.get("rule"))
