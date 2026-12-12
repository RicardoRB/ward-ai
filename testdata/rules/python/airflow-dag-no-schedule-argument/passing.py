from airflow import DAG

scheduled = DAG("scheduled", schedule="@daily")
legacy = DAG("legacy", schedule_interval=None)
timed = DAG("timed", timetable=None)
forwarded = DAG("forwarded", **{"schedule": None})

with DAG("manual", schedule=None) as dag:
    pass

# DAG("in a comment")
text = 'DAG("in a string")'


def helper(DAG):
    return DAG
