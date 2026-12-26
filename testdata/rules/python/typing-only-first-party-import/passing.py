from __future__ import annotations

from typing import TYPE_CHECKING

import requests
from passing_peer import Model, make

if TYPE_CHECKING:
    from passing_peer import Other


def build(model: Model, other: Other) -> requests.Session:
    return make()
