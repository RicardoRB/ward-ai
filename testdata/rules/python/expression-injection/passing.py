import numexpr
from flask import request
from sympy import sympify


def fixed():
    return sympify("x**2 + 1")


def numeric():
    return sympify(int(request.args["value"]))


def mapped():
    return numexpr.evaluate("a + b", local_dict={"a": request.args["a"]})
