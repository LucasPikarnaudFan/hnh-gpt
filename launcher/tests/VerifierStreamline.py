"""Vérifier la plage HTTP et les six DLL à partir du ZIP x64 officiel non modifié.
Usage : py -3 launcher/tests/VerifierStreamline.py chemin/streamline-sdk-v2.14.16.zip
"""
from hashlib import sha256
from pathlib import Path
import re
import struct
import sys
import zipfile

root = Path(__file__).resolve().parents[2]
cs = (root / "launcher/src/KitStreamline.cs").read_text(encoding="utf-8")
host = (root / "duo/online/Duo-C22-42/hote-local.cjs").read_text(encoding="utf-8")
refs = dict(re.findall(r'"([^"]+\.dll)": "([a-f0-9]{64})"', host))
if len(refs) != 6:
    raise ValueError("Inventaire du salon Duo")
with Path(sys.argv[1]).open("rb") as f, zipfile.ZipFile(f) as z:
    f.seek(0)
    digest = sha256()
    for chunk in iter(lambda: f.read(1024 * 1024), b""):
        digest.update(chunk)
    if digest.hexdigest() != "32041e51db0cab709a271b72a352281b690c2abbd669a827809401a5dd23956b":
        raise ValueError("Archive SDK inattendue")
    rows = []
    for name, expected in refs.items():
        member = z.getinfo("bin/x64/" + name)
        if member.compress_type != zipfile.ZIP_DEFLATED or sha256(z.read(member)).hexdigest() != expected:
            raise ValueError(name)
        f.seek(member.header_offset + 26)
        offset = member.header_offset + 30 + sum(struct.unpack("<HH", f.read(4)))
        rows.append((offset, name, member.compress_size, member.file_size, expected))
    start = min(row[0] for row in rows)
    length = max(row[0] + row[2] for row in rows) - start
    f.seek(start)
    part = f.read(length)
    if f"Start={start}, Length={length}," not in cs or sha256(part).hexdigest() not in cs:
        raise ValueError("Plage incorrecte")
    for pos, name, packed, size, expected in rows:
        if f'new Plugin("{name}",{pos-start},{packed},{size},"{expected}")' not in cs:
            raise ValueError(name)
    print(f"Streamline x64, {len(rows)} DLL identiques au Duo, {length} octets vérifiés.")
