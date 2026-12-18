from __future__ import annotations

import requests
from violating_peer import Model


def build(model: Model) -> requests.Session:
    return requests.Session()
