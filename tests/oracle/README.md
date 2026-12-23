# Independent check (numpy, no lcms)
1. `python -m venv devtools/venv` and `devtools/venv/Scripts/python -m pip install numpy`
2. `cargo build`
3. `devtools/venv/Scripts/python tests/oracle/independent_calibrite.py` (add a profile path to check another profile, `-v` for worst points). Exit 0 means in-gamut diff <= 1e-5.
