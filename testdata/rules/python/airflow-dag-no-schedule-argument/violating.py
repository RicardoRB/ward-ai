from airflow import DAG

daily = DAG("daily", start_date=None)

with DAG("nightly", catchup=False) as dag:
    pass

bare = DAG("bare")
