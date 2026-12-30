// The editor "Sample": shared parts of H01 to H05.

// The tab bar of the program with the new tab "Sample" lit, and the tab "Letters" that is there now.
function sampleTab(){const tabs=document.querySelector('.tabs');if(!tabs)return;
  tabs.querySelectorAll('.tab').forEach(t=>t.classList.remove('on'));
  tabs.querySelectorAll('.kbd').forEach(k=>k.remove());
  const q=document.querySelector('.search');if(q)q.style.minWidth='0';
  tabs.children[2].insertAdjacentHTML('afterend',`<span class="tab on">${icon('wave',13)}Sample</span><span class="tab"><span style="display:inline-grid;place-items:center;width:15px;height:15px;border-radius:4px;background:var(--ctl);color:#fff;font:500 10px Montserrat">A</span>Letters</span>`)}

// ---- waves ----
// A filled wave from how loud it is: env(t) for t from 0 to 1 gives 0 to 1.
function envPath(w,h,env,seed,step){
  const r=rng(seed),n=Math.floor(w/(step||1.4)),mid=h/2;let up=[],dn=[];
  for(let i=0;i<=n;i++){const t=i/n,a=Math.max(.012,Math.min(1,env(t)))*(.7+.3*r())*mid*.93,x=(t*w).toFixed(1);
    up.push(x+' '+(mid-a).toFixed(1));dn.push(x+' '+(mid+a*(.86+.14*r())).toFixed(1))}
  return 'M'+up.join('L')+'L'+dn.reverse().join('L')+'Z'}
// Hits that die away: [where 0..1, how loud, how fast it dies].
const hitsEnv=hits=>t=>{let a=.02;for(const h of hits)if(t>=h[0])a=Math.max(a,h[1]*Math.exp(-(t-h[0])*h[2]));return a};

// The song of H03 to H05: 87 bars of 4 beats at 93.5 BPM. b is beats from its start.
const SONG={bars:87,bpm:93.5};
const drumsOn=bar=>bar>=9&&bar<85&&!(bar>=57&&bar<61);
const voiceOn=bar=>(bar>=9&&bar<57)||(bar>=61&&bar<81);
const chorus=bar=>(bar>=25&&bar<41)||(bar>=61&&bar<81);
const STEM={
  drums:b=>{const bar=Math.floor(b/4)+1,p=b%4;if(!drumsOn(bar))return .01;
    let a=0;for(const k of [[0,1,7],[1,.82,6],[2.5,.95,7],[3,.82,6]])if(p>=k[0])a=Math.max(a,k[1]*Math.exp(-(p-k[0])*k[2]));
    const e=(p*2)%1;return Math.max(a,.24*Math.exp(-e*9))},
  bass:b=>{const bar=Math.floor(b/4)+1,p=b%4;if(bar<5||bar>=85||(bar>=57&&bar<59))return .01;
    let a=0;for(const k of [[0,.66,.55,1.4],[1.5,.5,.9,.45],[2,.62,.55,1.4],[3.5,.48,.9,.45]])if(p>=k[0]&&p<k[0]+k[3])a=Math.max(a,k[1]*Math.exp(-(p-k[0])*k[2]));return a},
  voice:b=>{const bar=Math.floor(b/4)+1;if(!voiceOn(bar))return .01;const q=b%16;
    if(!((q>=.5&&q<6.2)||(q>=8.5&&q<13.4)))return .015;
    return (.3+.3*Math.abs(Math.sin(b*2.3)))*(.6+.4*Math.abs(Math.sin(b*.9+1)))*(chorus(bar)?1.15:.9)},
  rest:b=>{const bar=Math.floor(b/4)+1;if(bar>=86)return .08;return (.26+.08*Math.sin(b/5))*(chorus(bar)?1.5:1)*(bar<3?.5:1)},
  mix:b=>Math.min(1,Math.max(STEM.drums(b),STEM.bass(b)*.85,STEM.voice(b)*.8)*.86+STEM.rest(b)*.42),
};
// The wave of one lane of the song, for the beats b0 to b1.
const songPath=(kind,b0,b1,w,h,seed,step)=>envPath(w,h,t=>STEM[kind](b0+t*(b1-b0)),seed,step);
// The grid lines, the bar numbers and the hits of the song for the beats b0 to b1. x is 0 to 1.
function songGrid(b0,b1){const g=[],h=[];
  for(let b=Math.ceil(b0);b<=b1;b++)g.push({x:(b-b0)/(b1-b0),bar:b%4===0?b/4+1:0});
  for(let e=Math.ceil(b0*2);e<b1*2;e++){const b=e/2,bar=Math.floor(b/4)+1,p=b%4;if(!drumsOn(bar))continue;
    h.push({x:(b-b0)/(b1-b0),s:p===0||p===2.5?1:p===1||p===3?.8:.32})}
  return {grid:g,hits:h}}

// ---- the list at the left ----
// bench: [{n,len,sub,on}]  mods: [{name,c,type,free,slots:[{n,name,sub,on,drop}]}]
function smpList(o){
  const bench=o.bench.map(s=>`<div class="sl-r ${s.on?'on':''}">${icon('wave',13)}<span class="nm">${s.n}</span><small>${s.sub||''}</small><small class="mono">${s.len}</small></div>`).join('');
  const mods=o.mods.map(m=>`<div class="sl-h">${chip(m.name,m.c)}<small>${m.type}</small><span class="grow"></span><small>${m.free}</small></div>`+
    m.slots.map(s=>`<div class="sl-r ${s.on?'on':''} ${s.free?'free':''} ${s.drop?'drop':''}"><span class="n">${s.n}</span><span class="nm">${s.name}</span><small>${s.sub||''}</small></div>`).join('')).join('');
  return `<div class="side" style="width:300px"><div class="shead"><h4>Samples</h4><span class="grow"></span><span class="btn sm">${icon('folder',11)}Load a file...</span></div>
   <div class="sbody" style="gap:2px;padding:6px 8px">
    <div class="sl-h"><span class="cap">Bench</span><span class="grow"></span><small>in no slot</small></div>${bench}
    <div class="sl-h" style="padding-top:14px"><span class="cap">In modules</span></div>${mods}
    <span class="grow"></span>
    <div class="note" style="padding:6px 4px">A click opens a sample. A drag of the selection from the wave to a slot sends it there.</div>
   </div></div>`}

// ---- the tools ----
const B=(t,ic,cls)=>`<span class="btn sm ${cls||''}">${ic?icon(ic,11):''}${t}</span>`;
// o: {name,from,c,loop}
const smpTitle=o=>`<div class="sm-bar">${icon('wave',15)}<b class="nm">${o.name}</b>${o.from}<span class="grow"></span>
  <span class="btn sm green">${icon('play',10)}Play ${kbd('Space')}</span><span class="btn sm ${o.loop?'on':''}">${icon('loop',11)}Loop</span><span class="sep"></span>${B('Reset')}${B('Save a copy...','save')}</div>`;
// o: {snap,split,sens,found,stems,fade,gain,rate,bits}
const smpTools=o=>`<div class="sm-bar"><span class="btn sm sq">${icon('undo',12)}</span><span class="btn sm sq" style="transform:scaleX(-1)">${icon('undo',12)}</span><span class="sep"></span>
  ${B('Trim')}${B('Cut','scissors')}${B('Copy')}${B('Paste')}${B('Delete')}${B('Silence')}<span class="sep"></span>
  ${B('Fade in')}${B('Fade out')}${field(o.fade||'all',{w:58,mono:1,unit:'ms'})}${B('Reverse')}${B('Normalise')}${B('Gain')}${field(o.gain||'+1.0',{w:66,mono:1,unit:'dB'})}<span class="sep"></span>
  <span class="lb">Rate</span>${field(o.rate||'44.1 kHz',{w:84,mono:1,dd:1})}<span class="lb">Bits</span>${field(o.bits||'16',{w:50,mono:1,dd:1})}
  <span class="grow"></span><span class="btn sm ${o.stems?'on':''}">${icon('split',12)}Stems...</span></div>
 <div class="sm-bar"><span class="lb">Snap</span>${seg(['Off','Zero crossing','Hits','Beats','Bars','Markers'],o.snap)}<span class="sep"></span>
  <span class="lb">Split</span>${field(o.split,{w:138,dd:1})}${o.sens!=null?`<span class="lb" style="margin-left:4px">Sensitivity</span>${hfader(o.sens,80)}`:''}${B('Split','scissors')}${o.found?`<span class="chip">${o.found}</span>`:''}<span class="sep"></span>${B('Add marker '+kbd('K'))}${B('Clear')}
  <span class="grow"></span><span class="btn sm sq">${icon('minus',11)}</span>${B('Fit')}${B('To selection')}<span class="btn sm sq">${icon('plus',11)}</span></div>`;
// o: {bpm,sel,sig,grid,note}
const smpTempo=o=>`<div class="sm-tempo"><span class="lb">Tempo</span>${field(o.bpm,{w:96,mono:1,unit:'BPM'})}${B('/2')}${B('x2')}${B('Tap')}${B('Detect','target')}<span class="sep"></span>
  <span class="lb">The selection is</span>${field(o.sel,{w:46,mono:1})}<span class="lb">bars</span>${B('Set the tempo')}<span class="sep"></span>
  ${B('Bar 1 here')}<span class="lb" style="margin-left:4px">Signature</span>${field(o.sig||'4/4',{w:52,mono:1})}<span class="sep"></span>
  <span class="lb">Grid</span>${seg(['Steady','Follows the beats'],o.grid||0)}<span class="grow"></span>${o.note||''}${B('Song to this tempo','next')}</div>`;

// ---- the wave ----
// o: {headW, ov:{d,w,h,c,vp:[a,b],sel:[a,b]}, ruler:[{x,t,cls}], lanes:[{name,sub,c,d,w,h,chl,solo,mute,tick,off}],
//     grid:[{x,bar}], hits:[{x,s}], marks:[{x,n,pk}], picked:[[a,b]], sel:[a,b], play:x, tip:[x,top,text]}
function smpView(o){const hw=o.headW||0,pc=x=>(x*100).toFixed(3)+'%';
  const ov=o.ov,inset=`left:${hw}px`;
  let over='';
  (o.grid||[]).forEach(g=>over+=`<span class="sm-gl ${g.bar?'b':''}" style="left:${pc(g.x)}"></span>`);
  (o.hits||[]).forEach(h=>over+=`<span class="sm-hit" style="left:${pc(h.x)};height:${Math.round(4+h.s*9)}px;opacity:${(.35+.65*h.s).toFixed(2)}"></span>`);
  (o.picked||[]).forEach(p=>over+=`<span class="sm-pk" style="left:${pc(p[0])};width:${pc(p[1]-p[0])}"></span>`);
  if(o.sel)over+=`<span class="sm-sel" style="left:${pc(o.sel[0])};width:${pc(o.sel[1]-o.sel[0])}"></span>`;
  (o.marks||[]).forEach(m=>over+=`<span class="sm-mk ${m.pk?'pk':''}" style="left:${pc(m.x)}"><b>${m.n}</b></span>`);
  if(o.play!=null)over+=`<span class="sm-ph" style="left:${pc(o.play)}"></span>`;
  if(o.tip)over+=`<div class="tt" style="left:${pc(o.tip[0])};top:${o.tip[1]}px;margin-left:8px">${o.tip[2]}</div>`;
  const lanes=o.lanes.map(l=>`<div class="sm-lane ${l.off?'off':''}">${hw?`<div class="sm-lh" style="width:${hw}px;--c:${l.c}"><b>${l.name}</b>${l.sub?`<small>${l.sub}</small>`:''}
     <div class="sm-sm"><i class="k s ${l.solo?'on':''}">S</i><i class="k m ${l.mute?'on':''}">M</i><span class="grow"></span>${l.tick==null?'':`${cb(l.tick)}<small>send</small>`}</div></div>`:''}
    <div class="sm-w">${l.chl?`<span class="chl">${l.chl}</span>`:''}<span class="zero"></span><svg viewBox="0 0 ${l.w} ${l.h}" preserveAspectRatio="none"><path d="${l.d}" fill="${l.c2||`color-mix(in srgb,${l.c} 62%,var(--ink))`}"/></svg></div></div>`).join('');
  return `<div class="sm-view">
   <div class="sm-ov"><div style="position:absolute;top:0;bottom:0;right:0;${inset}"><svg width="100%" height="32" viewBox="0 0 ${ov.w} 32" preserveAspectRatio="none"><path d="${ov.d}" fill="var(--ink4)"/></svg>
     ${ov.sel?`<span class="osel" style="left:${pc(ov.sel[0])};width:${pc(ov.sel[1]-ov.sel[0])}"></span>`:''}<span class="vp" style="left:${pc(ov.vp[0])};width:${pc(ov.vp[1]-ov.vp[0])}"></span></div></div>
   <div class="sm-rul"><div style="position:absolute;top:0;bottom:0;right:0;${inset}">${o.ruler.map(r=>`<span class="${r.cls||''}" style="left:${pc(r.x)}">${r.t||''}</span>`).join('')}</div></div>
   <div class="sm-lanes" style="position:relative">${lanes}<div class="sm-over" style="${inset}">${over}</div></div></div>`}
const smpInfo=a=>`<div class="sm-info">${a.map(t=>`<span>${t}</span>`).join('')}</div>`;

// ---- the panel at the right ----
// rows: [[n,name,start,length,picked]]
const slicesList=(rows,heads)=>`<div><div class="sc-row h"><span></span><span>${heads[0]}</span><span style="text-align:right">${heads[1]}</span><span style="text-align:right">${heads[2]}</span></div>
  ${rows.map(r=>`<div class="sc-row ${r[4]?'on':''}"><span class="n">${r[0]}</span><span>${r[1]}</span><span class="mono">${r[2]}</span><span class="mono">${r[3]}</span></div>`).join('')}</div>`;
const hst=(a,cur)=>`<div class="hst">${a.map((h,i)=>`<div class="${i===cur?'on':i>cur?'re':''}">${icon(i===cur?'chevR':i>cur?'undo':'check',11)}${h[0]}<small>${h[1]||''}</small></div>`).join('')}</div>`;

// The modules of the project "Low Tide" that load a sample, for the list.
const MODS={
  brk:{name:'Break',c:C.brown,type:'Beat slicer'},
  kit:{name:'Kit',c:C.orange,type:'Sample player'},
  clips:{name:'Clips',c:C.teal,type:'Clip player'},
  grains:{name:'Grains',c:C.violet,type:'Granular synth'},
};
function lowTide(on,drop){const s=(n,name,sub,key)=>({n,name,sub,on:!!key&&on===key,drop:!!key&&drop===key});
  return [
   Object.assign({},MODS.brk,{free:'14 of 16 free',slots:[s(1,'Dusty break','2 bars','brk1'),s(2,'Amen cut','1 bar','brk2')]}),
   Object.assign({},MODS.kit,{free:'10 of 16 free',slots:[s(1,'Kick deep','','kit1'),s(2,'Snare tight'),s(3,'Hat closed'),s(4,'Clap wide'),s(7,'Rim 2'),s(10,'Crash')]}),
   Object.assign({},MODS.clips,{free:'5 of 8 free',slots:[s(1,'Pad swell','8 bars'),s(2,'Vinyl noise','4 bars'),s(3,'Riser','2 bars')]}),
   Object.assign({},MODS.grains,{free:'1 slot',slots:[s(1,'Choir tail','0:06','grains1')]}),
  ]}
const BENCH=on=>[{n:'Night drive.flac',len:'3:42',sub:on==='stems'?'4 stems':'',on:on==='night'||on==='stems'},{n:'Rain on tin.wav',len:'0:48',on:on==='rain'}];
