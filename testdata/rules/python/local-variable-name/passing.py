from orders import Order


def compute(value):
    total = value + 1
    Order.objects.create(quantity=total)
    Order.objects.update(quantity=2)
    return total


def configure(mock_Client, TABLE):
    mock_Client.return_value.Status = 200
    TABLE["Key"] = 1

    class Settings:
        Debug = True
        Name: str = "x"

    return Settings
