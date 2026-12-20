"""Definisi model + praproses.

Fitur udah jadi dari features.csv (432 fitur), jadi praprosesnya cuma z-score.
Scaler sengaja ditaruh di dalam Pipeline biar rerata/std dihitung dari data latih aja
(kalau di luar, data uji ikut kehitung = bocor).
"""
from __future__ import annotations

from sklearn.discriminant_analysis import LinearDiscriminantAnalysis
from sklearn.linear_model import LogisticRegression
from sklearn.pipeline import Pipeline
from sklearn.preprocessing import StandardScaler


def pipeline_garis_dasar(cfg: dict) -> Pipeline:
    p = cfg["model"]["garis_dasar"]
    return Pipeline([
        ("skala", StandardScaler()),
        ("klf", LogisticRegression(C=p["C"], max_iter=p["max_iter"], random_state=cfg["seed"])),
    ])


def pipeline_utama(cfg: dict) -> Pipeline:
    # LDA + shrinkage karena sampel (58) jauh lebih sedikit dari fitur (432)
    # pakai solver lsqr soalnya yang svd ga bisa shrinkage; hasilnya tetap W x + b
    return Pipeline([
        ("skala", StandardScaler()),
        ("klf", LinearDiscriminantAnalysis(solver="lsqr")),
    ])


def grid_utama(cfg: dict) -> dict:
    return {"klf__shrinkage": list(cfg["model"]["utama"]["grid_shrinkage"])}
