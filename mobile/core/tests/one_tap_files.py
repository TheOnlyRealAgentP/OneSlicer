"""Makes the files for one_tap_print.steps: usage one_tap_files.py DIR PATH/TO/orca"""
import json,os,struct,sys,zipfile
OUT,P=sys.argv[1]+'/',sys.argv[2]+'/resources/profiles/'
os.makedirs(OUT,exist_ok=True)

def box(x,y,z,ox=0,oy=0,oz=0):
    v=[(ox+a*x,oy+b*y,oz+c*z) for a in(0,1) for b in(0,1) for c in(0,1)]
    return [t for a,b,c,d in ((0,1,3,2),(4,6,7,5),(0,4,5,1),(2,3,7,6),(0,2,6,4),(1,5,7,3)) for t in((v[a],v[b],v[c]),(v[a],v[c],v[d]))]
def stl(t): return b'\0'*80+struct.pack('<I',len(t))+b''.join(struct.pack('<12fH',0,0,0,*[c for p in x for c in p],0) for x in t)
for n,t in (('box',box(20,20,5)),('box2',box(20,20,5)),('plank',box(60,20,4)),('huge',box(420,30,5)),('tall',box(30,30,400)),('table',box(20,20,20)+box(60,20,4,-20,0,20))):
    open(OUT+n+'.stl','wb').write(stl(t))
open(OUT+'broken.stl','wb').write(b'solid nothing'); open(OUT+'broken.zip','wb').write(b'PK\3\4 no zip')
with zipfile.ZipFile(OUT+'parts.zip','w',zipfile.ZIP_DEFLATED) as z:
    for n,b in (('Set/lid.stl',box(20,20,3)),('Set/base.stl',box(25,25,6)),('Set/arm.stl',box(40,8,4)),('../../evil.stl',box(5,5,5))): z.writestr(n,stl(b))
    z.writestr('Set/readme.txt','x')

# two-color projects with the shipped settings of the K2 Plus: one for it, one that says it is for another printer
index={}
for v in ('Creality','OrcaFilamentLibrary'):
    for d,_,fs in os.walk(P+v):
        for f in fs:
            if f.endswith('.json'):
                try: j=json.load(open(d+'/'+f))
                except Exception: continue
                index.setdefault((j.get('type'),j.get('name')),j)
def flat(t,n):
    j=index[(t,n)]; out=flat(t,j['inherits']) if j.get('inherits') else {}
    for i in j.get('include',[]) or []: 
        if (t,i) in index: out.update(flat(t,i))
    out.update(j); return out
machine=flat('machine','Creality K2 Plus 0.4 nozzle')
procs=[n for t,n in index if t=='process' and 'K2 Plus 0.4' in n and '0.20mm' in n]; fils=[n for t,n in index if t=='filament' and n.startswith('Generic PLA @') and 'K2 Plus' in n] or [n for t,n in index if t=='filament' and 'PLA @' in n and 'K2 Plus' in n]
process=flat('process',procs[0]); fil=flat('filament',fils[0])
drop={'type','inherits','from','setting_id','instantiation','name','include','filament_id','compatible_printers','compatible_printers_condition','compatible_prints','compatible_prints_condition','renamed_from','description'}
cfg={k:v for k,v in machine.items() if k not in drop}; cfg.update({k:v for k,v in process.items() if k not in drop})
for k,v in fil.items():
    if k not in drop: cfg[k]=(v*2)[:2] if isinstance(v,list) and len(v)==1 else v
cfg.update({'from':'project','name':'project_settings','version':'2.5.5.0','printer_settings_id':'Creality K2 Plus 0.4 nozzle','print_settings_id':procs[0],'filament_settings_id':[fils[0]]*2,
 'different_settings_to_system':['layer_height;wall_loops;enable_prime_tower','','',''],'inherits_group':['','','',''],'filament_colour':['#1050E0','#E02020'],'layer_height':'0.24','wall_loops':'4','enable_prime_tower':'1','nozzle_diameter':['0.4'],'flush_volumes_matrix':['0','280','280','0'],'flush_volumes_vector':['140']*4})
def mesh(x,y,z,ox=0):
    v=[(ox+a*x,b*y,c*z) for a in(0,1) for b in(0,1) for c in(0,1)]; f=[(0,1,3,2),(4,6,7,5),(0,4,5,1),(2,3,7,6),(0,2,6,4),(1,5,7,3)]
    return '<mesh><vertices>'+''.join(f'<vertex x="{a}" y="{b}" z="{c}"/>' for a,b,c in v)+'</vertices><triangles>'+''.join(f'<triangle v1="{a}" v2="{b}" v3="{c}"/><triangle v1="{a}" v2="{c}" v3="{d}"/>' for a,b,c,d in f)+'</triangles></mesh>'
model='<?xml version="1.0" encoding="UTF-8"?>\n<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021"><metadata name="Application">OrcaSlicer-2.5.5</metadata><metadata name="BambuStudio:3mfVersion">1</metadata><resources>'+f'<object id="1" type="model">{mesh(20,20,4)}</object><object id="2" type="model">{mesh(16,16,4)}</object></resources><build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 100 120 0" printable="1"/><item objectid="2" transform="1 0 0 0 1 0 0 0 1 200 120 0" printable="1"/></build></model>'
settings='<?xml version="1.0" encoding="UTF-8"?>\n<config>'+''.join(f'<object id="{i}"><metadata key="name" value="Block {i}"/><metadata key="extruder" value="{i}"/><part id="{i}" subtype="normal_part"><metadata key="name" value="Block {i}"/></part></object>' for i in(1,2))+'<plate><metadata key="plater_id" value="1"/><metadata key="locked" value="false"/>'+''.join(f'<model_instance><metadata key="object_id" value="{i}"/><metadata key="instance_id" value="0"/></model_instance>' for i in(1,2))+'</plate></config>'
types='<?xml version="1.0" encoding="UTF-8"?>\n<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>'
rels='<?xml version="1.0" encoding="UTF-8"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>'
for name,change in (('own.3mf',{}),('other.3mf',{'printer_model':'Bambu Lab A1','printer_settings_id':'Bambu Lab A1 0.4 nozzle'})):
    with zipfile.ZipFile(OUT+name,'w',zipfile.ZIP_DEFLATED) as z:
        for n,d in (('[Content_Types].xml',types),('_rels/.rels',rels),('3D/3dmodel.model',model),('Metadata/model_settings.config',settings),('Metadata/project_settings.config',json.dumps({**cfg,**change},indent=1))): z.writestr(n,d)
open(OUT+'broken.3mf','wb').write(open(OUT+'own.3mf','rb').read()[:3000])
