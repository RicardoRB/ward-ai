from __future__ import annotations

import os
from decimal import Decimal
import datetime
import click
from django.http import HttpResponse


def total(amount: Decimal, base: os.PathLike) -> Decimal:
    return amount


def view(request, when: datetime.date) -> HttpResponse:
    return HttpResponse(click.style("ok"))
