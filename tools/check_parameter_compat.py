"""Check issued disk names and legacy control contracts independently of the new UI order."""
from pathlib import Path
import json,re
ROOT=Path(__file__).resolve().parents[1]
def contracts(source):
    out={}
    for m in re.finditer(r'\b(float|check|color|popup)\(\s*p\s*,\s*([A-Z]\w*)\s*,',source):
        at=m.end();depth=1;quoted=False;escaped=False;end=None
        for i in range(at,len(source)):
            c=source[i]
            if quoted:
                if escaped:escaped=False
                elif c=='\\':escaped=True
                elif c=='"':quoted=False
            elif c=='"':quoted=True
            elif c=='(':depth+=1
            elif c==')':
                depth-=1
                if depth==0:end=i;break
        assert end is not None
        body=source[at:end].lstrip();assert body.startswith('"')
        name_end=body.index('"',1)
        rest=body[name_end+1:].strip().lstrip(',').strip().rstrip(',').strip()
        assert m.group(2) not in out,'duplicate registration '+m.group(2)
        out[m.group(2)]={'type':m.group(1),'contract':re.sub(r'\s+','',rest)}
    return out
def main():
    if not __debug__:
        raise SystemExit("Parameter checks require Python without -O.")
    fixture=json.loads((ROOT/'tests/fixtures/factory_defaults_v3.json').read_text(encoding='utf-8'))
    current=contracts((ROOT/'src/host.rs').read_text(encoding='utf-8'))
    for key,value in fixture.items():
        actual=current.get(key)
        if key=='LabelMode':
            assert actual and actual['type']=='popup' and actual['contract'].startswith('&["Coordinates","CustomText",') and actual['contract'].endswith('],1'), 'Changed issued Label Content entries/default'
        else:assert actual==value,f'Changed legacy range/options/backfill contract: {key}' 
    previous=json.loads((ROOT/'tests/fixtures/parameter_ids_v4_3.json').read_text(encoding='utf-8'))
    names=re.findall(r'^\s+(\w+),\s*$',(ROOT/'src/params.rs').read_text(encoding='utf-8'),re.M)
    assert set(previous)<=set(names) and len(names)==len(set(names))
    assert names[:len(previous)]==list(previous), 'Released enum order changed'
    issued=json.loads((ROOT/'tests/fixtures/parameter_names_v4_4_1.json').read_text(encoding='utf-8'))
    assert len(issued)==124 and names[:124]==issued,'Released v4.4.1 parameter names/ordinals changed'
    issued=json.loads((ROOT/'tests/fixtures/parameter_names_v4_5.json').read_text(encoding='utf-8'))
    assert len(issued)==133 and names[:133]==issued,'Released v4.5 parameter names/ordinals changed'
    issued=issued+['BakeExport']
    assert len(issued)==134 and names[:134]==issued,'Released v4.7.5 parameter names/ordinals changed'
    print(f'PASS: {len(issued)} released names/enum indices and {len(fixture)} legacy ranges/options/backfill values retained; factory overrides covered by factory_defaults tests.')
if __name__=='__main__':main()
