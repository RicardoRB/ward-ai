from airflow.models import Variable

region = Variable.get("region")

with open("f") as handle:
    size = Variable.get("size", default_var=1)
