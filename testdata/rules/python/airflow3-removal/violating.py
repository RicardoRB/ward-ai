from airflow.decorators import task


def run(context, **kwargs):
    day = context["execution_date"]
    previous = kwargs["prev_ds"]
    following = context.get("next_ds")
    fallback = kwargs.get("tomorrow_ds", None)
    return day, previous, following, fallback


@task
def task_reading():
    context = get_current_context()
    return context["execution_date"]
