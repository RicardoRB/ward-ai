from __future__ import annotations

import os
import requests
from typing import TYPE_CHECKING
from yaml import Node, safe_load
from passing_peer import helper

if TYPE_CHECKING:
    from flask import Flask


def fetch(session: requests.Session) -> object:
    return requests.get("https://example.test")


def load(node: Node, app: Flask, base: os.PathLike) -> object:
    return safe_load("")


def assist(value: helper) -> None:
    return None
