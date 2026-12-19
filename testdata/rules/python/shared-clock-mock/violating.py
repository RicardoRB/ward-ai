import asyncio
import time
from unittest import mock
from unittest.mock import patch


def test_sleep(monkeypatch):
    with patch("worker.time.sleep") as slept:
        slept.assert_not_called()
    monkeypatch.setattr("service.asyncio.sleep", lambda delay: None)
    with patch.object(worker.time, "sleep"):
        pass
    monkeypatch.setattr(worker.asyncio, "sleep", fake)
    worker.time.sleep = fake
    del worker.time.monotonic
