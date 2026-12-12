import pandas as pd

frame = pd.DataFrame()
frame = frame.drop(columns=["a"])
frame.sort_values("a", inplace=False)
# frame.drop(inplace=True)
_text = "frame.drop(inplace=True)"
