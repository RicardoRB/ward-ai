# Copyright 2026 Ward AI.
"""Routes of the auth blueprint."""

from flask import Blueprint

from shop.pricing import total

bp = Blueprint("auth", __name__)


@bp.route("/login")
def login() -> str:
    """Answers the login route."""
    return "login"


@bp.route("/price")
def price() -> str:
    """Answers the price route."""
    return str(total(1, 2))
