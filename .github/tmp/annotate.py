import json, sys
# Compiler messages (cargo --message-format=json) as annotations, a few to each.
out=[]
for line in open(sys.argv[1], errors='replace'):
    try: m=json.loads(line)
    except ValueError: continue
    m=m.get('message') if m.get('reason')=='compiler-message' else None
    if not m or m['level'] not in sys.argv[2:]: continue
    r=m['rendered']
    if r not in out: out.append(r)
esc=lambda t:t.replace('%','%25').replace('\r','%0D').replace('\n','%0A')
print('::notice title=count::%d'%len(out))
chunk='';n=0
for r in out+[None]:
    if r is None or len(chunk)+len(r)>3500:
        if chunk and n<9: print('::error title=rust::'+esc(chunk)); n+=1
        chunk=''
    if r: chunk+=r[:3000]+'\n'
