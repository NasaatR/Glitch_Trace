/* GlitchTrace coordinate import. Made by Nasaat. Select the source for manual JSX. */
(function(){
 var data = /*GLITCHTRACE_DATA*/{};
 var target = /*GLITCHTRACE_TARGET*/null;
 function stop(m){if(target)throw new Error(m);alert(m);return m;}
 function finite(n){return typeof n==="number"&&isFinite(n);}
 var comp,source;
 if(target){comp=app.project&&app.project.itemByID(target.comp);source=app.project&&app.project.layerByID(target.layer);if(!(comp instanceof CompItem)||!source||source.containingComp!==comp)return stop("The GlitchTrace source layer is no longer available.");}
 else{comp=app.project&&app.project.activeItem;if(!(comp instanceof CompItem)||comp.selectedLayers.length!==1)return stop("Select the original source layer in the active composition.");source=comp.selectedLayers[0];}
 if(!finite(source.stretch)||!source.stretch||!data.regions||!data.regions.length)return stop("No coordinate samples to import.");
 var complete=data.comp_time_complete===true,planned=[],i,j;
 if(source.timeRemapEnabled&&!complete)return stop("Use Track Animation for Time Remapping. Snapshot exports retain source times.");
 var dt=finite(comp.frameDuration)&&comp.frameDuration>0?comp.frameDuration:1/25;
 for(i=0;i<data.regions.length;i++){
  var r=data.regions[i],samples=[];
  if(!r.samples||!finite(r.index)||r.index<1)return stop("Invalid coordinate track.");
  for(j=0;j<r.samples.length;j++){var s=r.samples[j];if(!finite(s.cx)||!finite(s.cy)||(!finite(s.comp_time)&&(!finite(s.time)||complete)))return stop("Invalid coordinate sample or incomplete composition clock.");var t=finite(s.comp_time)?s.comp_time:source.startTime+s.time*source.stretch/100;if(!finite(t))return stop("Invalid coordinate time.");if(t>=0&&t<comp.duration&&t>=source.inPoint&&t<source.outPoint)samples.push({t:t,p:[s.cx,s.cy,0]});}
  samples.sort(function(a,b){return a.t-b.t;});var unique=[];for(j=0;j<samples.length;j++){if(unique.length&&Math.abs(samples[j].t-unique[unique.length-1].t)<1e-9)unique[unique.length-1]=samples[j];else unique.push(samples[j]);}samples=unique;
  if(samples.length){var first=samples[0].t,last=samples[samples.length-1].t;var a=finite(r.in_time)?r.in_time:first,b=finite(r.out_time)?r.out_time:last+dt;a=Math.max(0,source.inPoint,a);b=Math.min(comp.duration,source.outPoint,b);if(a>first+1e-8||b<=last||b<=a)return stop("Invalid track lifetime.");planned.push({index:r.index,samples:samples,inTime:a,outTime:b});}
 }
 if(!planned.length)return stop("Samples are outside the source layer's active time range.");var created=[];app.beginUndoGroup("GlitchTrace Import Coordinates");
 try{
  for(i=0;i<planned.length;i++){var p=planned[i],layer=comp.layers.addNull(comp.duration);created.push(layer);var id=String(p.index);while(id.length<3)id="0"+id;layer.name="GlitchTrace_"+id;layer.comment="GlitchTrace "+data.version+": tracked coordinates; "+source.name;var position=layer.property("ADBE Transform Group").property("ADBE Position"),times=[],values=[];
   // Constant-size per-key expression; no repeated whole-track search.
   for(j=0;j<p.samples.length;j++){var sample=p.samples[j];times.push(sample.t);position.expression="var q=thisComp.layer("+source.index+").toComp(["+sample.p.join(",")+"],time);[q[0],q[1]];";var value=position.valueAtTime(sample.t,false);if(!value||(value.length!==2&&value.length!==3)||!finite(value[0])||!finite(value[1]))throw new Error("Source transform produced invalid coordinates.");values.push([value[0],value[1]]);}
   position.expression="";position.setValuesAtTimes(times,values);layer.inPoint=p.inTime;layer.outPoint=p.outTime;for(j=1;j<=position.numKeys;j++)position.setInterpolationTypeAtKey(j,KeyframeInterpolationType.LINEAR,KeyframeInterpolationType.LINEAR);
  }
  var message="Created "+created.length+" GlitchTrace Nulls. Use Undo to remove the import.";if(!target)alert(message);return message;
 }catch(error){for(i=created.length-1;i>=0;i--){try{created[i].remove();}catch(ignore){}}return stop("Import stopped; created layers removed. "+error.toString());}finally{app.endUndoGroup();}
}());
