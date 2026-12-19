from __future__ import annotations

import os
from datetime import date, datetime
from decimal import Decimal
from pathlib import Path
from typing import Optional
from uuid import UUID

import typer
from fastapi import FastAPI
from pydantic import BaseModel

app = FastAPI()
cli = typer.Typer()


def total(amount: Decimal, base: Optional[str]) -> Decimal:
    return amount + Decimal(os.getcwd())


class Order(BaseModel):
    placed: datetime


@app.get("/orders")
def orders(since: date) -> None:
    return None


@cli.command()
def export(target: Path) -> None:
    return None


class Derived(Order):
    key: UUID
