import json, urllib.request, zipfile
get=lambda u: urllib.request.urlopen(u, timeout=120).read()
m=json.loads(get('https://piston-meta.mojang.com/mc/game/version_manifest_v2.json'))
v=next(x for x in m['versions'] if x['id']=='26.3')
open('/tmp/c.jar','wb').write(get(json.loads(get(v['url']))['downloads']['client']['url']))
z=zipfile.ZipFile('/tmp/c.jar'); z.extractall('/tmp/res',[n for n in z.namelist() if n.startswith('assets/')])
