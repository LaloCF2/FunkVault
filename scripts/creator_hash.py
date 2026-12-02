"""Huella de la clave del Modo creador (la usa el workflow).

Lee la clave de la variable CREATOR_KEY y escribe la huella.
Debe coincidir con src/lib/creator.js: sha256 repetido 50 000 veces sobre "funkvault-creador:" + clave.
"""
import hashlib
import os

ROUNDS = 50000
key = os.environ.get("CREATOR_KEY", "").strip()
h = hashlib.sha256(("funkvault-creador:" + key).encode("utf-8")).digest()
for _ in range(ROUNDS - 1):
    h = hashlib.sha256(h).digest()
print(h.hex())
