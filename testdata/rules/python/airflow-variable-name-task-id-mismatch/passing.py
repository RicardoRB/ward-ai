from airflow.operators.python import PythonOperator

extract = PythonOperator(task_id="extract", python_callable=print)
dynamic = PythonOperator(task_id=name, python_callable=print)
plain = make_task(task_id="other")
# wrong = PythonOperator(task_id="right")
text = 'wrong = PythonOperator(task_id="right")'
