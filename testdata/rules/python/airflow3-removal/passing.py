from airflow.decorators import task


def run(context, **kwargs):
    day = context["logical_date"]
    start = kwargs["data_interval_start"]
    other = context.get("ds")
    data = {"execution_date": 1}
    return day, start, other, data["execution_date"]


def plain_helper(values):
    context = {"execution_date": 1}
    kwargs = {}
    return context["execution_date"], kwargs.get("prev_ds"), values


context = {"execution_date": 1}
value = context["execution_date"]
