from airflow.operators.python import PythonOperator

extract = PythonOperator(task_id="load", python_callable=print)
transform = BashOperator(task_id="Transform", bash_command="true")
