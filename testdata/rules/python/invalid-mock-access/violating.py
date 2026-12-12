from unittest import mock


def test_call():
    handler = mock.Mock()
    handler.called_once_with(1)
    handler.not_called()
    handler.has_calls([])
