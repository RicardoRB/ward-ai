from __future__ import annotations

import click
import requests
from django.http import HttpRequest
from yaml import Node


def fetch(session: requests.Session, node: Node) -> None:
    return None


def view(request: HttpRequest) -> None:
    click.echo("ok")
