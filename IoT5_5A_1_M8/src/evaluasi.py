"""Hitung metrik. Yang utama Macro-F1 + balanced accuracy (sesuai panduan), akurasi cuma tambahan."""
from __future__ import annotations

import numpy as np
from sklearn.metrics import accuracy_score, balanced_accuracy_score, confusion_matrix, f1_score


def metrik_lipatan(y_uji: np.ndarray, y_pred: np.ndarray) -> dict:
    # macro-F1 cuma dari kelas yang ADA di data uji lipatan ini
    # kalau nebak ke kelas yang ga ada, tetap dihitung salah
    hadir = np.unique(y_uji)
    return {
        "macro_f1": float(f1_score(y_uji, y_pred, labels=hadir, average="macro", zero_division=0)),
        "balanced_accuracy": float(balanced_accuracy_score(y_uji, y_pred)),
        "akurasi": float(accuracy_score(y_uji, y_pred)),
    }


def ringkas(nilai: list[float]) -> dict:
    a = np.asarray(nilai, dtype=float)
    return {
        "rerata": float(a.mean()),
        "simpangan_baku": float(a.std(ddof=1)) if len(a) > 1 else 0.0,
        "min": float(a.min()),
        "maks": float(a.max()),
        "per_lipatan": [float(v) for v in a],
    }


def matriks_kerancuan(y_true, y_pred, n_kelas: int) -> np.ndarray:
    return confusion_matrix(y_true, y_pred, labels=list(range(n_kelas)))
