"""Audit du contrat .ir68.budget avant publication. Aucune dépendance externe."""
import json, struct, sys
from pathlib import Path
from object51 import Object

def read_profile(data):
    obj=Object(data)
    if obj.names.count('.ir68.budget')!=1: raise ValueError('profil absent ou multiple')
    i=obj.names.index('.ir68.budget')
    if any(s[1] in (4,9) and s[7]==i for s in obj.sh):raise ValueError('profil relogeable')
    raw=obj.contents(i)
    if len(raw)!=64:raise ValueError('taille du profil')
    keys='version hz refresh min max divisor cycles graphics engine game stack io line reserve screen irq'.split()
    p=dict(zip(keys,struct.unpack('>16I',raw)))
    if not (p['version']==1 and p['hz']>0 and p['refresh']>0 and 1<=p['divisor']<=255 and
            p['cycles']==p['refresh']*p['divisor'] and
            0<p['min']*p['cycles']<=p['hz']<=p['max']*p['cycles'] and
            p['graphics']>0 and p['graphics']%128==0 and 0<p['irq']<=p['refresh'] and
            0<p['line']<=p['line']+p['reserve']<=96 and 0<p['screen']<=381 and
            sum(p[k] for k in ('engine','game','stack','io'))<=0xf300):
        raise ValueError('profil incompatible')
    return p

def nat(x):
    if type(x)!=int or x<0 or x>0xffffffff:raise ValueError('entier hors limites')
    return x

def inspect(p,spec):
    # Les intervalles mémoire et de durée de vie sont tous semi-ouverts.
    groups=('engine','game','io','stack')
    bounds={};start=0x100000
    for g in groups:
        bounds[g]=(start,start+p[g]);start+=p[g]
    errors=[];unknown=[];margin={};rom={};ranges=[]
    def cap(key,x,m):
        if x is None:unknown.append(key);return
        delta=m-nat(x)
        margin[key]=delta
        if delta<0:errors.append(key)
    for k in ('P','C','S','M1','V','padding'):
        val=spec.get('rom',{}).get(k)
        if val is None:unknown.append('rom.'+k)
        else:rom[k]=nat(val)
    cap('graphics',rom.get('C'),p['graphics'])
    if 'C' in rom and rom['C']%128:errors.append('tuile incomplète')
    ram=spec.get('ram',[])
    names=set()
    for r in ram:
        name=r['name'];g=r['group'];addr=nat(r['start']);end=addr+nat(r['bytes'])
        lo=nat(r['from']);hi=nat(r['to'])
        if name in names or not name or end<=addr or hi<=lo or g not in groups:raise ValueError('allocation invalide')
        names.add(name)
        if addr<bounds[g][0] or end>bounds[g][1] or addr%2:errors.append('ram.'+name)
        for tag,l,h,a,b in ranges:
            if max(l,lo)<min(h,hi) and max(a,addr)<min(b,end):errors.append(tag+' / '+name)
        ranges.append((name,lo,hi,addr,end))
    for g in groups:
        if not any(r['group']==g for r in ram):unknown.append('ram.'+g)
    live=sorted({x for _,l,h,_,_ in ranges for x in (l,h)})
    peak=max((sum(b-a for _,l,h,a,b in ranges if l<=x<h)for x in live),default=0)
    if not spec.get('frames'):unknown.append('frames')
    for j,f in enumerate(spec.get('frames',[])):
        key='frame.'+str(j)+'.'
        for prop,limit in [('line',p['line']),('peak',p['line']+p['reserve']),('columns',p['screen'])]:
            cap(key+prop,f.get(prop),limit)
        if all(f.get(k)!=None for k in ['line','peak','columns']) and not f['line']<=f['peak']<=f['columns']:
            errors.append(key+'colonnes incohérentes')
        irq=f.get('vblanks',[])
        if len(irq)!=p['divisor']:errors.append(key+'nombre IRQ')
        for q,x in enumerate(irq):cap(key+'irq.'+str(q),x,p['irq'])
        costs=f.get('phases',{})
        required=('game','transform','visibility','intersections','tiles','allocation','controls')
        for tag in required:
            if costs.get(tag) is None:unknown.append(key+tag)
        # Tous les coûts connus, même en présence de phases supplémentaires.
        for tag,x in costs.items():
            if x is None:unknown.append(key+tag)
        partial=sum(nat(x) for x in list(costs.values())+irq if x is not None)
        cap(key+'known_cycles',partial,p['cycles'])
    if spec.get('exhaustive') is not True:unknown.append('couverture')
    return dict(status='refus' if errors else 'incomplet' if unknown else 'dans les limites déclarées',
                errors=errors,unknown=sorted(set(unknown)),remaining=margin,
                rom=rom,known_rom=sum(rom.values()),regions=bounds,declared_ram_peak=peak)

def main():
    if len(sys.argv)!=3:raise SystemExit('budget104.py profil.o description.json')
    result=inspect(read_profile(Path(sys.argv[1]).read_bytes()),json.loads(Path(sys.argv[2]).read_text()))
    print(json.dumps(result,ensure_ascii=False,indent=2))
    return 2 if result['errors'] else 3 if result['unknown'] else 0
if __name__=='__main__':sys.exit(main())
