from unittest import mock


def test_call():
    handler = mock.Mock()
    handler.assert_called_once_with(1)
    handler.assert_not_called()
    handler.assert_has_calls([])
    return handler.called


# handler.not_called()
TEXT = "handler.not_called()"
