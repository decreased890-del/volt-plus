import base64, glob, json, os, subprocess
lines=[]
for f in sorted(glob.glob('/tmp/shots/*.png')):
    body=json.dumps({'content':base64.b64encode(open(f,'rb').read()).decode(),'encoding':'base64'})
    r=subprocess.run(['gh','api','-X','POST',f"repos/{os.environ['GITHUB_REPOSITORY']}/git/blobs",'--input','-'],input=body,capture_output=True,text=True)
    lines.append(os.path.basename(f)+' '+(json.loads(r.stdout).get('sha','?') if r.stdout else r.stderr[:200]))
text='\n'.join(lines)+'\n'+open('/tmp/out.txt',errors='replace').read()[-2500:]
print('::notice title=shots::'+text.replace('%','%25').replace('\n','%0A'))
