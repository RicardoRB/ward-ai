from airflow.models import Variable


def read_region():
    return Variable.get("region")


class Reader:
    def load(self):
        return Variable.get("size")


settings = {}.get("region")
# Variable.get("region")
text = 'Variable.get("region")'
