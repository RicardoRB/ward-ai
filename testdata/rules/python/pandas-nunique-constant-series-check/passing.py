import pandas as pd

series = pd.Series()
constant = (series == series.iloc[0]).all()
two = series.nunique() == 2
count = series.nunique()
# series.nunique() == 1
_text = "series.nunique() == 1"
