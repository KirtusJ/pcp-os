"""Assemble the standalone workstation from its checked-in programs and source packages."""
from pathlib import Path
import zipfile

root = Path(__file__).resolve().parent
target = root / 'dist/pcp-native-studio-0.1.0.zip'
target.parent.mkdir(exist_ok=True)
files = [root / 'README.md', root / 'bundle.py']
for folder in ('boot', 'paint', 'vector'):
    files.extend(f for f in (root / folder).rglob('*') if f.is_file() and '__pycache__' not in f.parts and f.suffix != '.pyc')
temporary = target.with_suffix('.tmp')
with zipfile.ZipFile(temporary, 'w') as archive:
    for file in sorted(files):
        name = file.relative_to(root).as_posix()
        archive.writestr(zipfile.ZipInfo(name, (2026, 12, 3, 0, 0, 0)), file.read_bytes(),
                         compress_type=zipfile.ZIP_DEFLATED, compresslevel=6)
temporary.replace(target)
print(target.name)
