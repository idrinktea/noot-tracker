// Letters family (G01 to G05): a pattern grid with letter columns, and the pieces of the editor of a letter. Loaded after ui.js and pat.js.
const LC='#7448bd';
// A <b>, not a <span>: the grid styles every span of its heading row.
const ltr=(l,cls)=>`<b class="ltr ${cls||''}">${l}</b>`;
// The 26 letters as a grid of small buttons. st={A:'on'|'has'|'pick'...}: on = filled, has = outlined, anything else free.
const letterGrid=(st)=>`<span class="lgrid">${'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('').map(l=>ltr(l,st[l]||'free')).join('')}</span>`;
// The example project: what each letter moves.
const LET={
 A:{n:'Sweep',w:'3 settings',p:'4 patterns'},
 B:{n:'Space',w:'4 settings',p:'4 patterns'},
 C:{n:'Repeat',w:'2 settings',p:'2 patterns'},
 D:{n:'',w:'Pad pitch 2',p:'1 pattern'},
 E:{n:'Detune',w:'2 settings',p:'no pattern yet'}};
// A "Letters" tab in the top bar, after Pattern. The shared shell has five tabs.
function lettersTab(on){const tabs=document.querySelector('.tabs');if(!tabs)return;
  if(on)tabs.querySelectorAll('.tab').forEach(t=>t.classList.remove('on'));
  tabs.children[2].insertAdjacentHTML('afterend',`<span class="tab ${on?'on':''}">${ltr('A').replace('class="ltr','style="width:15px;height:15px;font-size:10px" class="ltr')}Letters</span>`)}
// A tracker grid as pgrid draws it, with letter columns.
// cols: {k,l} as for pgrid, {k:'gap'}, or a letter column {k:'par',ch:6,L:'A',l:'Sweep',st:''|'grey'|'part'|'dead',mk:'song'}
// groups: {name,n,c,note} for tracks. A letter column makes its own heading.
function lgrid(o){
  const fs=o.fs||15,cw=fs*0.602,rh=o.rh||24,from=o.from||0,bpb=o.bpb||4;
  const wOf=c=>c.k==='gap'?19:Math.round((c.ch||CWID[c.k])*cw)+12;
  const rnw=40;let width=rnw+o.cols.reduce((a,c)=>a+wOf(c),0);
  let g=`<div class="pgroups"><span style="width:${rnw}px;border-top-color:transparent;background:none;padding:0"></span>`,i=0;
  o.groups.forEach(gr=>{let w=0;for(let k=0;k<gr.n;k++)w+=wOf(o.cols[i++]);g+=`<span style="width:${w}px;--c:${gr.c}">${gr.name}${gr.note?`<i style="font:300 10px Montserrat;color:var(--ink3);font-style:normal">${gr.note}</i>`:''}</span>`});
  let bg='',x=rnw;o.cols.forEach((c,j)=>{const w=wOf(c);
    if(j>=i){if(c.k==='gap')g+=`<span style="width:${w}px;border-top-color:transparent;background:none;padding:0"></span>`;
      else g+=`<span class="lh ${c.st||''}" style="width:${w}px">${ltr(c.L,c.st==='grey'?'grey':c.st==='dead'?'dead':'')}${c.st==='part'?'<i class="half"></i>':''}${c.mk?`<i class="mk">${c.mk}</i>`:''}</span>`;
      if(c.st==='grey')bg+=`<div class="lcolbg" style="left:${x}px;width:${w}px"></div>`}
    x+=w});
  g+='</div>';
  const head=`<div class="phead"><span class="prn"></span>${o.cols.map(c=>c.k==='gap'?'<span class="pgap" style="height:22px"></span>':`<span class="pc" style="width:${wOf(c)}px">${c.l||''}</span>`).join('')}</div>`;
  let rows='';
  for(let r=from;r<o.to;r++){const d=o.data[r]||[];
    const cls=(r%(o.rpb*bpb)===0?'bar':r%o.rpb===0?'beat':'')+(o.play===r?' play':'')+(o.cur&&o.cur[0]===r?' cur':'');
    rows+=`<div class="prow ${cls}"><span class="prn">${String(r).padStart(2,'0')}</span>`;
    o.cols.forEach((c,j)=>{if(c.k==='gap'){rows+='<span class="pgap"></span>';return}
      const v=d[j],isCur=o.cur&&o.cur[0]===r&&o.cur[1]===j;
      rows+=`<span class="pc ${c.k} ${v?'':'e'} ${v==='OFF'?'off':''} ${c.st==='grey'||c.st==='dead'?'grey':''} ${isCur?'csr':''}" style="width:${wOf(c)}px">${v||EMP[c.k]}</span>`});
    rows+='</div>'}
  return {width,html:`<div class="pg" style="--fs:${fs}px;--rh:${rh}px;width:${width}px;flex:none">${g}${head}${rows}${bg}</div>`};
}
// One line of what a letter moves, for a panel: module chip, setting, and how.
const mv=(m,c,s,how,off)=>`<div class="row" style="gap:6px;min-height:22px;${off?'opacity:.5':''}">${chip(m,c)}<span>${s}</span><span class="grow"></span><span class="mono dim" style="font-size:11px">${how}</span></div>`;
// A small graph of how a cell value becomes a place between min and max. f: 0..1 -> 0..1, at: the value that is tried.
function curveGraph(f,at,w,h){w=w||54;h=h||30;let d='';for(let i=0;i<=24;i++){const x=i/24;d+=(i?'L':'M')+(2+x*(w-4)).toFixed(1)+' '+(h-2-f(x)*(h-4)).toFixed(1)}
  return `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" style="display:block;border-radius:5px;background:var(--well);border:1px solid var(--line2);flex:none"><path d="${d}" fill="none" stroke="${LC}" stroke-width="1.6"/><circle cx="${(2+at*(w-4)).toFixed(1)}" cy="${(h-2-f(at)*(h-4)).toFixed(1)}" r="2.8" fill="var(--accent)" stroke="var(--m0)" stroke-width="1"/></svg>`}
