import pandas as pd

series = pd.Series()
constant = series.nunique() == 1
varied = series.nunique() > 1
