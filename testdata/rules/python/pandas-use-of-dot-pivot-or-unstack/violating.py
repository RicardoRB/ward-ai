import pandas as pd

frame = pd.DataFrame()
wide = frame.pivot(index="a", columns="b")
other = frame.unstack()
