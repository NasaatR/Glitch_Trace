/* Execute the actual generated JSX in a contract mock. This is NOT AE execution. */
const fs=require('fs'),vm=require('vm'),assert=require('assert');
const file=process.argv[2];if(!file)throw Error('Generated JSX path required');
const script=fs.readFileSync(file,'utf8'),direct=fs.readFileSync(file.replace(/coordinates\.jsx$/,'coordinates-direct.jsx'),'utf8');let checks=0;
function execute(options={}){
    const alerts=[];let began=0,ended=0,imports=0;
    function CompItem(){}
    const comp=new CompItem();comp.duration=10;comp.frameDuration=0.04;comp.items=[];
    const source={name:'Original source',startTime:2,stretch:options.reverse?-100:100,inPoint:0,outPoint:10,timeRemapEnabled:!!options.remap,
        toComp(p,t){assert(Number.isFinite(t));return [100+p[0]*2,50+p[1]*3,0];}};
    Object.defineProperty(source,'index',{get(){return comp.items.indexOf(source)+1;}});comp.items.push(source);
    comp.selectedLayers=options.noSelection?[]:[source];source.containingComp=comp;
    comp.layer=function(index){assert(index>0&&index<=comp.items.length);return comp.items[index-1];};
    comp.layers={addNull(){const number=imports++;let expr='',times=[],values=[];const position={numKeys:0,
        get expression(){return expr;},set expression(value){expr=value;},
        valueAtTime(t,pre){assert.strictEqual(pre,false);if(options.fail&&number===1)throw Error('Injected host failure');const out=vm.runInNewContext(expr,{time:t,thisComp:comp});return options.threeD&&Array.isArray(out)?[out[0],out[1],0]:out;},
        setValuesAtTimes(ts,vs){assert(ts.every((n,i)=>Number.isFinite(n)&&(i===0||n>ts[i-1])));assert.equal(ts.length,vs.length);times=ts.slice();values=vs.map(v=>Array.from(v));this.numKeys=ts.length;},
        setInterpolationTypeAtKey(k,a,b){assert(k>=1&&k<=this.numKeys);assert.equal(a,'LINEAR');assert.equal(b,'LINEAR');},get result(){return{times,values,expr};}};
        const layer={property(name){assert.equal(name,'ADBE Transform Group');return{property(name){assert.equal(name,'ADBE Position');return position;}};},remove(){comp.items.splice(comp.items.indexOf(this),1);},position};
        comp.items.unshift(layer);return layer;}};
    const app={project:{activeItem:options.direct?null:comp,itemByID:id=>id===42?comp:null,layerByID:id=>id===7&&!options.missing?source:null},beginUndoGroup(){began++;},endUndoGroup(){ended++;}};
    const context={app,CompItem,alert:m=>alerts.push(m),KeyframeInterpolationType:{LINEAR:'LINEAR'}};
    let actual=options.direct?direct:script;
    if(options.compTime){const m=script.match(/var data = (.*);/);assert(m);const data=JSON.parse(m[1]);data.regions.forEach(r=>r.samples.forEach((s,i)=>s.comp_time=4-i*0.04));actual=script.replace(m[0],'var data = '+JSON.stringify(data)+';');}
    if(options.data){const m=actual.match(/var data = (.*);/);assert(m);actual=actual.replace(m[0],'var data = '+JSON.stringify(options.data)+';');}
    let result,error;try{result=vm.runInNewContext(actual,context,{timeout:3000});}catch(e){error=e;}
    return{comp,source,alerts,began,ended,result,error};
}
for(const reverse of [false,true]){
    const result=execute({reverse});assert.equal(result.comp.items.length,3);assert.equal(result.began,1);assert.equal(result.ended,1);
    const nulls=result.comp.items.filter(l=>l!==result.source);assert(nulls.every(l=>l.position.result.times.length===3));
    assert(nulls.every(l=>l.position.result.expr===''));assert(nulls.every(l=>l.inPoint===l.position.result.times[0]&&Math.abs(l.outPoint-l.position.result.times.slice(-1)[0]-.04)<1e-8));assert(nulls.every(l=>l.position.result.values.every(p=>p.length===2&&p.every(Number.isFinite))));
    const first=nulls.find(l=>l.name==='GlitchTrace_001');const expectedTime=reverse?1:3;
    const at=first.position.result.times.indexOf(expectedTime);assert(at>=0);assert.deepEqual(first.position.result.values[at],[150,95]);checks++;
}
const mapped=execute({compTime:true});const one=mapped.comp.items.find(l=>l.name==='GlitchTrace_001');assert(one.position.result.times.includes(4));checks++;
for(const options of [{noSelection:true},{remap:true}]){const result=execute(options);assert.equal(result.comp.items.length,1);assert.equal(result.began,0);checks++;}
const failure=execute({fail:true});assert.equal(failure.comp.items.length,1);assert.equal(failure.comp.items[0],failure.source);assert.equal(failure.began,1);assert.equal(failure.ended,1);assert(failure.alerts.some(s=>s.includes('created layers removed')));checks++;
assert(!script.includes('Привет')&&!script.includes('injected'));checks++;
for(const options of [{direct:true,noSelection:true},{direct:true,reverse:true}]){const r=execute(options);assert(!r.error);assert.equal(r.comp.items.length,3);assert(r.result.startsWith('Created 2 '));assert.equal(r.alerts.length,0);assert.equal(r.began,1);assert.equal(r.ended,1);checks++;}
for(const options of [{direct:true,missing:true},{direct:true,remap:true},{direct:true,fail:true}]){const r=execute(options);assert(r.error);assert.equal(r.comp.items.length,1);assert.equal(r.began,r.ended);checks++;}
const baked=JSON.parse(fs.readFileSync(file.replace(/coordinates\.jsx$/,'range.json'),'utf8'));
let full=execute({direct:true,remap:true,data:baked});assert(!full.error);assert.equal(full.comp.items.length,4);assert.equal(full.alerts.length,0);
for(const r of baked.regions){const l=full.comp.items.find(l=>l.name==='GlitchTrace_'+String(r.index).padStart(3,'0'));assert(l);assert.equal(l.inPoint,r.in_time);assert.equal(l.outPoint,r.out_time);assert.deepEqual(l.position.result.times,r.samples.map(s=>s.comp_time));assert(l.position.result.times.every(t=>t>=l.inPoint&&t<l.outPoint));}checks++;
assert.equal(full.comp.items.find(l=>l.name==='GlitchTrace_4096').position.result.times.length,125);checks++;
let incomplete=JSON.parse(JSON.stringify(baked));delete incomplete.regions[0].samples[0].comp_time;let bad=execute({direct:true,remap:true,data:incomplete});assert(bad.error);assert.equal(bad.began,0);checks++;
let outside=JSON.parse(JSON.stringify(baked));outside.regions[0].samples.push({comp_time:10,time:10,cx:0,cy:0});let clipped=execute({direct:true,data:outside});assert(!clipped.error);assert(!clipped.comp.items.some(l=>l!==clipped.source&&l.position.result.times.includes(10)));checks++;
let duplicate=JSON.parse(JSON.stringify(baked));duplicate.regions[0].samples.push(duplicate.regions[0].samples[0]);assert(!execute({direct:true,data:duplicate}).error);checks++;
let lifetime=JSON.parse(JSON.stringify(baked));lifetime.regions[0].out_time=lifetime.regions[0].in_time;let invalid=execute({direct:true,data:lifetime});assert(invalid.error);assert.equal(invalid.began,0);checks++;
let rolled=execute({direct:true,remap:true,fail:true,data:baked});assert(rolled.error);assert.equal(rolled.comp.items.length,1);assert.equal(rolled.began,rolled.ended);checks++;
let spatial3d=execute({direct:true,threeD:true,data:baked});assert(!spatial3d.error);assert.equal(spatial3d.comp.items.length,4);assert(spatial3d.comp.items.filter(l=>l!==spatial3d.source).every(l=>l.position.result.values.every(v=>v.length===2&&v.every(Number.isFinite))));checks++;
process.stdout.write(JSON.stringify({checks,contract:'generated JSX import: forward/reverse transforms, source-index changes, keyframe sorting, legacy remap guard, complete comp-clock remap bake,125-frame animation,birth/death trims,ID4096,dedup,invalid clocks/lifetimes,rollback',after_effects_execution:'not run; Node contract mock only'},null,2)+'\n');
