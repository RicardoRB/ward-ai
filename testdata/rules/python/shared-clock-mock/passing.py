import time
from types import SimpleNamespace
from unittest.mock import patch


def test_sleep(monkeypatch):
    with patch("time.sleep"):
        pass
    with patch("worker.sleep"):
        pass
    with patch("worker.time", SimpleNamespace(sleep=fake)):
        pass
    monkeypatch.setattr(worker, "time", SimpleNamespace(sleep=fake))
    with patch.object(time, "sleep"):
        pass
    time.sleep(1)
    worker.time.sleep(1)
    self.time.sleep(1)
