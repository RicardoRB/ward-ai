# Copyright 2026 Ward AI.
"""Routes of the blog blueprint."""

from flask import Blueprint

bp = Blueprint("blog", __name__)


@bp.route("/posts")
def posts() -> str:
    """Answers the posts route."""
    return "posts"
