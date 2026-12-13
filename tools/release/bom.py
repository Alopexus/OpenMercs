"""Record workspace package names and third-party versions without checkout locations."""
import json,sys,re
from pathlib import Path
from hashlib import sha256
data=json.load(sys.stdin)
lock=Path('Cargo.lock').read_bytes()
dependencies=[]
for part in lock.decode().split('[[package]]')[1:]:
    pkg=dict(re.findall('^(name|version|checksum) = "([^"]+)"',part,re.M))
    if pkg.get('name') and pkg.get('version'):
        dependencies.append(pkg)
json.dump({"schema":1,"lock_sha256":sha256(lock).hexdigest(),"workspace":sorted(p['name'] for p in data['packages']),"locked":dependencies},sys.stdout,sort_keys=True,indent=2)
