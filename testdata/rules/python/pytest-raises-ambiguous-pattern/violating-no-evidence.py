def test_messages(raises):
    with raises(ValueError, match="bad value: 1.5"):
        pass
