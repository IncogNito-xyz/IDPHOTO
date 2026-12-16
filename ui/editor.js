'use strict';
const $=id=>document.getElementById(id);
const all=selector=>Array.from(document.querySelectorAll(selector));
const icon=name=>'<svg class="icon" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">'+icons[name]+'</svg>';
$('logo').innerHTML=logo;
all('[data-icon]').forEach(el=>{el.insertAdjacentHTML('afterbegin',icon(el.dataset.icon));if(el.title)el.setAttribute('aria-label',el.title)});
const send=(action,props={})=>window.ipc.postMessage(JSON.stringify({action,...props}));
const jpeg=data=>'data:image/jpeg;base64,'+data;
const clamp=(n,min,max)=>Math.max(min,Math.min(max,n));
const bytes=n=>n>=1048576?(n/1048576).toFixed(2)+' MB':(n/1024).toFixed(1)+' KB';
const files=[];
let current=null,loaded=null,pending=0,saving=0,token=0,timer,toastTimer,drag=null,original=false;
let prefs={size:{width:111,height:96,quality:85},light:false,ext:'jpg',grid:true};
const size=()=>prefs.size;
const failures=[];
let menuOwner=null;
function toast(text){
  clearTimeout(toastTimer);
  $('toast').textContent=text;$('toast').hidden=false;
  toastTimer=setTimeout(()=>$('toast').hidden=true,3600);
}
function dialog(title,text,action,callback){
  $('heading').textContent=title;$('content').textContent=text;$('actions').replaceChildren();
  function add(label,cls,fn){
    const b=document.createElement('button');b.className=cls;b.textContent=label;
    b.onclick=()=>{$('dialog').close();fn?.()};$('actions').append(b);
  }
  if(action)add('Cancelar','outline');
  add(action||'Aceptar','primary',callback);
  $('dialog').showModal();
}
$('close').onclick=()=>$('dialog').close();
$('aboutLogo').innerHTML=logo;
$('aboutClose').onclick=()=>$('about').close();
function showCredits(groups){
  $('authorLinks').replaceChildren();
  $('repositories').replaceChildren();
  for(const [category,links] of groups){
    let container=$('authorLinks');
    if(category!=='IDPhoto'){
      const label=document.createElement('dt');
      label.textContent=category;
      container=document.createElement('dd');
      container.className='creditLinks';
      $('repositories').append(label,container);
    }
    for(const [name,url] of links){
      const link=document.createElement('a');
      link.href=url;
      link.title=url;
      link.textContent=name;
      link.insertAdjacentHTML('beforeend',icon('arrow-up-right'));
      link.onclick=e=>{
        e.preventDefault();
        $('linkError').hidden=true;
        send('openLink',{url});
      };
      container.append(link);
    }
  }
}
const attr=(el,key,v)=>el.setAttribute(key,String(v));
function slider(el){
  el.style.setProperty('--pct',100*(el.value-el.min)/(el.max-el.min)+'%');
}
function settings(save=true){
  const {width,height,quality}=size();
  $('width').value=width;$('height').value=height;
  $('quality').value=quality;slider($('quality'));
  $('qualityValue').value=quality+' %';
  $('sizeLabel').textContent=width+' × '+height+' px';
  $('output').textContent=width+' × '+height+' px  ·  '+prefs.ext.toUpperCase()+'  '+quality+' %';
  document.documentElement.classList.toggle('light',prefs.light);
  $('theme').innerHTML=icon(prefs.light?'moon':'sun');
  $('theme').title=prefs.light?'Usar tema oscuro':'Usar tema claro';
  $('guides').hidden=!prefs.grid;
  for(const ext of ['jpg','jpeg']){
    $(ext).classList.toggle('active',prefs.ext===ext);
    attr($(ext),'aria-pressed',prefs.ext===ext);
  }
  const grid=document.querySelector('[data-act="grid"]');
  grid.classList.toggle('active',prefs.grid);attr(grid,'aria-pressed',prefs.grid);
  if(save)send('settings',prefs);
}
function dimensions(f){
  const w=f.turn%2?f.h:f.w,h=f.turn%2?f.w:f.h;
  const {width,height}=size();
  const fit=Math.min(w/width,h/height);
  return {w,h,cw:width*fit/f.zoom,ch:height*fit/f.zoom};
}
function bound(f){
  f.zoom=clamp(f.zoom,1,30);
  const {w,h,cw,ch}=dimensions(f);
  f.x=clamp(f.x,cw/(2*w),1-cw/(2*w));
  f.y=clamp(f.y,ch/(2*h),1-ch/(2*h));
}
function center(f,index=f.face){
  f.face=index;f.x=f.y=.5;f.zoom=1;
  const face=f.faces[index];
  if(face){
    let [x,y,a,b]=face;
    for(let i=0;i<f.turn;i++) [x,y,a,b]=[1-y-b,x,b,a];
    const {w,h,cw,ch}=dimensions(f);
    f.zoom=Math.min(.51*ch/(b*h),.68*cw/(a*w));
    f.x=x+a/2;f.y=y+b*.5;
  }
  f.auto=true;bound(f);
}
function edit(f){
  const {id,x,y,zoom,turn}=f;return {id,x,y,zoom,turn};
}
function snapshot(f){return {...edit(f),face:f.face,auto:f.auto}}
function remember(f=current){
  if(!f)return;
  f.undo.push(snapshot(f));if(f.undo.length>70)f.undo.shift();
  f.redo.length=0;
}
function historyStep(direction){
  const f=current;if(!f?.[direction].length)return;
  f[direction==='undo'?'redo':'undo'].push(snapshot(f));
  Object.assign(f,f[direction].pop());
  if(f.auto)center(f);else bound(f);
  update();
}
function changeSize(width,height){
  if(![width,height].every(v=>Number.isInteger(v)&&v>=1&&v<=8192)||width*height>32000000){
    toast('Usa entre 1 y 8192 px por lado, hasta 32 megapíxeles.');settings(false);return;
  }
  Object.assign(size(),{width,height});
  for(const f of files){ if(f.auto)center(f);else bound(f) }
  settings();update();
}
function schedule(){
  clearTimeout(timer);const t=++token;
  if(!current||loaded!==current.id)return;
  $('bytes').textContent='Calculando…';$('saving').textContent='';
  timer=setTimeout(()=>send('sample',{edit:edit(current),size:size(),token:t}),180);
}
function layout(){
  const f=current;if(!f||loaded!==f.id)return;
  const {w,h,cw,ch}=dimensions(f);
  const rect=$('stage').getBoundingClientRect();
  const scale=original?Math.min(.94*rect.width/w,.94*rect.height/h):
    Math.min(.78*rect.width/cw,.76*rect.height/ch);
  const dx=original?0:(.5-f.x)*w*scale,dy=original?0:(.5-f.y)*h*scale;
  Object.assign($('photo').style,{
    width:f.w*scale+'px',height:f.h*scale+'px',
    transform:'translate(-50%,-50%) translate('+dx+'px,'+dy+'px) rotate('+f.turn*90+'deg)'
  });
  $('frame').style.width=cw*scale+'px';$('frame').style.height=ch*scale+'px';
  $('frame').hidden=original;$('originalTag').hidden=!original;
  return {w:w*scale,h:h*scale};
}
new ResizeObserver(layout).observe($('stage'));
function showOriginal(on){
  original=on;
  document.querySelector('[data-act="original"]').classList.toggle('active',on);
  layout();
}
function disable(action,condition){
  all('[data-act="'+action+'"]').forEach(b=>b.disabled=condition);
}
function status(){
  const f=current;
  const msg=saving?'Exportando '+saving+' '+(saving===1?'foto':'fotos')+'…':pending?'Procesando · '+pending+' pendientes':f?'Arrastra para mover · Rueda para acercar':'Procesamiento local';
  $('status').innerHTML=icon(f?'move':'hard-drive')+msg;
  $('meta').textContent=f?f.name+'  ·  '+f.w+' × '+f.h+' px  ·  '+bytes(f.bytes):'';
  $('count').textContent=files.length;
  $('noFiles').hidden=!!files.length||!!pending;
  $('empty').hidden=!!f||!!pending;
  $('scene').hidden=!f||loaded!==f.id;
  $('wait').hidden=!!f?loaded===f.id:!pending;
  const blocked=!!saving||!!pending||!files.length;
  disable('export',blocked);
  document.querySelector('[data-menu="export"]').disabled=blocked;
  document.querySelector('[data-act="export"]').innerHTML=icon('download')+(saving?'Exportando…':files.length?'Exportar '+files.length+(files.length===1?' foto':' fotos'):'Exportar fotos');
}
function update(resample=true){
  const f=current;
  status();
  for(const a of ['minus','plus','fit','original','left','right','reset'])disable(a,!f);
  disable('undo',!f?.undo.length);disable('redo',!f?.redo.length);
  disable('center',!f?.faces.length);
  $('zoom').disabled=!f;
  $('zoom').max=Math.max(600,Math.ceil((f?.zoom||1)*100));
  $('zoom').value=Math.round((f?.zoom||1)*100);slider($('zoom'));
  $('zoomValue').value=$('zoom').value+' %';
  $('mode').textContent=f?(f.auto&&f.faces.length?'Automático':'Manual'):'';
  $('moreFaces').hidden=!(f?.faces.length>1);
  $('moreFaces').textContent=f?(f.face+1)+' / '+f.faces.length:'';
  $('moreFaces').title='Elegir otro rostro';
  $('faceInfo').hidden=!f||f.faces.length===1;
  $('faceInfo').classList.toggle('warning',!f?.faces.length);
  $('faceInfo').textContent=f?.faces.length?'Elige un rostro con el contador.':'Sin rostro detectado. Ajusta el recorte.';
  if(f){
    const {cw,ch}=dimensions(f);
    const up=cw+0.001<size().width||ch+0.001<size().height;
    $('hint').textContent=up?'Se ampliará la foto. Puede perder nitidez.':'Se aplica a todas las fotos';
    $('hint').classList.toggle('warning',up);
  }else{
    $('hint').textContent='Se aplica a todas las fotos';$('hint').classList.remove('warning');
  }
  layout();if(resample)schedule();
}
function select(f){
  current=f;loaded=null;drag=null;showOriginal(false);
  $('sample').hidden=$('weight').hidden=true;
  $('result').firstElementChild.hidden=false;
  $('sample').removeAttribute('src');$('photo').removeAttribute('src');
  for(const el of $('list').children)el.classList.toggle('selected',+el.dataset.id===f?.id);
  if(f){
    send('show',{id:f.id});
    $('list').querySelector('.selected')?.scrollIntoView({block:'nearest'});
  }
  update();
}
function addItem(f){
  const item=document.createElement('div');item.className='item';item.dataset.id=f.id;
  item.tabIndex=0;item.setAttribute('role','button');item.title=f.name;
  item.innerHTML='<img alt=""><div><strong></strong><small></small></div><span class="state" data-icon></span><button class="remove square" title="Quitar foto" aria-label="Quitar foto">'+icon('x')+'</button>';
  item.querySelector('img').src=jpeg(f.thumb);delete f.thumb;
  item.querySelector('strong').textContent=f.name;
  item.querySelector('small').textContent=f.w+' × '+f.h+' px';
  let state=item.querySelector('.state');
  state.innerHTML=icon(f.faces.length?'scan-face':'circle-alert');state.title=f.faces.length?'Rostro detectado':'Revisar encuadre';
  state.classList.toggle('warning',!f.faces.length);
  item.onclick=()=>select(f);item.onkeydown=e=>{if(e.key==='Enter'&&e.target===item)select(f)};
  item.querySelector('button').onclick=e=>{e.stopPropagation();remove(f)};
  $('list').append(item);
}
function remove(f){
  if(!f||saving)return;
  const i=files.indexOf(f);
  files.splice(i,1);send('forget',{ids:[f.id]});
  $('list').querySelector('[data-id="'+f.id+'"]').remove();
  if(f===current)select(files[Math.min(i,files.length-1)]||null);
  else status();
}
function clearAll(){
  if(!files.length||saving||pending)return;
  dialog('Vaciar lote','Se quitarán todas las fotos y sus ajustes de esta sesión. Los originales se conservarán.','Vaciar lote',()=>{
    send('forget',{ids:files.map(f=>f.id)});files.length=0;$('list').replaceChildren();select(null);
  });
}
let batch=[];
function exportPhotos(one=false){
  if(!current||saving||pending)return;
  batch=(one?[current]:files).map(edit);
  $('exportTitle').textContent='Exportar '+batch.length+(batch.length===1?' foto':' fotos');
  $('summary').textContent=$('output').textContent;
  $('saveHint').textContent='Los nombres repetidos se numeran para conservar los originales.';
  $('saveHint').classList.remove('warning');
  $('destination').showModal();
  $('folder').focus();
}
$('browse').onclick=()=>send('folder');
$('cancelX').onclick=$('cancelSave').onclick=()=>$('destination').close();
$('saveForm').onsubmit=e=>{
  e.preventDefault();
  if(saving)return;
  const folder=$('folder').value.trim().replace(/^"|"$/g,'');
  saving=batch.length;status();
  send('export',{folder,edits:batch,size:size(),ext:prefs.ext});
  $('destination').close();
};
window.receive=msg=>{
  switch(msg.type){
    case 'ready':
      if(msg.prefs?.size)prefs=msg.prefs;
      showCredits(msg.credits);
      settings(false);update();break;
    case 'linkError':$('linkError').hidden=false;break;
    case 'drag':$('drop').hidden=!msg.over;break;
    case 'loading':$('drop').hidden=true;pending+=msg.count;status();break;
    case 'added':case 'failed':
      pending=Math.max(0,pending-1);
      if(msg.type==='added'){
        const f={...msg,turn:0,face:0,undo:[],redo:[]};
        files.push(f);center(f);addItem(f);if(!current)select(f);
      }else failures.push(msg.message);
      status();
      if(!pending&&failures.length)dialog('No se pudieron importar algunas fotos',failures.splice(0).join('\n'));
      break;
    case 'photo':
      if(current?.id!==msg.id)return;
      $('photo').onload=()=>{if(current?.id===msg.id){loaded=msg.id;update()}};
      $('photo').src=jpeg(msg.image);break;
    case 'sample':
      if(msg.token!==token||current?.id!==msg.id)return;
      $('sample').src=jpeg(msg.image);
      $('sample').hidden=$('weight').hidden=false;$('result').firstElementChild.hidden=true;
      $('bytes').textContent=bytes(current.bytes)+' → '+bytes(msg.bytes);
      const saved=Math.round((1-msg.bytes/current.bytes)*100);
      $('saving').textContent=saved>0?'−'+saved+' %':'';
      break;
    case 'error':
      $('wait').hidden=true;toast(msg.message);break;
    case 'progress':$('status').textContent='Exportando '+msg.done+' de '+saving+'…';break;
    case 'folder':$('folder').value=msg.folder;$('confirm').focus();break;
    case 'badFolder':
      saving=0;status();$('destination').showModal();
      $('saveHint').classList.add('warning');
      $('saveHint').textContent='Selecciona una carpeta existente o pega su ruta completa.';
      $('folder').focus();break;
    case 'saved':
      saving=0;status();
      dialog(msg.errors.length?'Exportación con errores':'Exportación completa',
        (msg.names.length===1?msg.names[0]:msg.names.length+' fotos guardadas')+'\n'+msg.folder+(msg.errors.length?'\n\n'+msg.errors.join('\n'):''));
      break;
  }
};
function zoomTo(n,start=true){
  if(!current)return;
  if(start)remember();
  showOriginal(false);
  current.auto=false;current.zoom=clamp(n,1,30);bound(current);update();
}
function act(a){
  const f=current;
  switch(a){
    case 'pick':send('pick');return;
    case 'exit':send('exit');return;
    case 'clear':clearAll();return;
    case 'export':exportPhotos();return;
    case 'single':exportPhotos(true);return;
    case 'defaults':
      prefs.ext='jpg';prefs.size.quality=85;changeSize(111,96);return;
    case 'theme':prefs.light=!prefs.light;settings();return;
    case 'grid':prefs.grid=!prefs.grid;settings();return;
    case 'help':dialog('Cómo usar IDPhoto','1. Arrastra fotos o pulsa Ctrl + O. Se procesan en este equipo.\n\n2. Define el ancho y el alto en píxeles para todo el lote. El marco conserva esa proporción.\n\n3. Arrastra la imagen dentro del marco y usa la rueda para acercar. Si hay varias caras, usa el contador para elegir otra. Revisa los retratos con aviso naranja.\n\n4. Elige el formato y la calidad. JPG y JPEG usan la misma compresión. Exporta el lote o solo la foto activa desde la flecha del botón. Los archivos existentes se conservan.');return;
    case 'keys':dialog('Atajos de teclado','Ctrl + O     Importar fotos\nCtrl + E     Exportar el lote\nCtrl + Mayús + E     Exportar la actual\nCtrl + Z / Ctrl + Y     Deshacer / Rehacer\n← / →     Cambiar de foto\n+ / −     Ajustar el zoom\nEspacio     Comparar con el original\nG     Mostrar u ocultar guías\nSupr     Quitar la foto activa');return;
    case 'about':
      $('linkError').hidden=true;
      $('about').showModal();
      $('about').querySelector('.aboutBody').scrollTop=0;
      return;
  }
  if(!f)return;
  if(a!=='original')showOriginal(false);
  switch(a){
    case 'original':showOriginal(!original);return;
    case 'remove':remove(f);return;
    case 'undo':historyStep('undo');return;
    case 'redo':historyStep('redo');return;
    case 'minus':zoomTo(f.zoom/1.1);return;
    case 'plus':zoomTo(f.zoom*1.1);return;
    case 'fit':remember();f.x=f.y=.5;zoomTo(1,false);return;
    case 'center':if(!f.faces.length)return;remember();center(f);break;
    case 'reset':remember();f.turn=0;center(f,0);break;
    case 'left':case 'right':
      remember();
      const right=a==='right';
      f.turn=(f.turn+(right?1:3))%4;
      [f.x,f.y]=right?[1-f.y,f.x]:[f.y,1-f.x];
      if(f.auto)center(f);else bound(f);
      break;
  }
  update();
}
function hideMenu(){
  $('menu').hidden=true;menuOwner?.classList.remove('active');menuOwner=null;
}
function menu(btn){
  if(menuOwner===btn){hideMenu();return}
  hideMenu();menuOwner=btn;
  const disabled=!current||!!pending||!!saving;
  const menus={
    file:[['Importar fotos','pick','Ctrl+O'],['Exportar lote','export','Ctrl+E',disabled],['Exportar foto actual','single','',disabled],null,['Salir','exit']],
    edit:[['Deshacer','undo','Ctrl+Z',!current?.undo.length],['Rehacer','redo','Ctrl+Y',!current?.redo.length],null,['Centrar rostro','center','',!current?.faces.length],['Restablecer foto','reset','',!current],['Quitar foto','remove','Supr',!current||saving]],
    view:[[prefs.grid?'Ocultar guías':'Mostrar guías','grid','G'],[original?'Ver recorte':'Ver original','original','Espacio',!current],['Ajustar al marco','fit','',!current],null,[prefs.light?'Tema oscuro':'Tema claro','theme']],
    help:[['Cómo usar IDPhoto','help'],['Atajos de teclado','keys'],['Acerca de IDPhoto','about']],
    batch:[['Añadir fotos','pick','Ctrl+O'],['Quitar foto activa','remove','Supr',!current||saving],['Vaciar lote','clear','',disabled]],
    export:[['Exportar foto actual','single','',disabled],['Exportar lote','export','Ctrl+E',disabled]],
    presets:[[111,96],[96,111],[300,300],[354,472],[413,531],[600,600],[1200,1500]].map(([w,h])=>[w+' × '+h+' px',()=>changeSize(w,h),w===size().width&&h===size().height?'✓':'']),
    faces:current?.faces.map((_,i)=>['Rostro '+(i+1),()=>{remember();center(current,i);showOriginal(false);update()},current.face===i?'✓':''])
  };
  const panel=$('menu');panel.replaceChildren();
  for(const row of menus[btn.dataset.menu]){
    if(!row){panel.append(document.createElement('hr'));continue}
    const [name,cmd,key,off]=row;
    const b=document.createElement('button');b.textContent=name;b.disabled=!!off;
    const k=document.createElement('small');k.textContent=key||'';b.append(k);
    b.onclick=()=>{hideMenu();if(typeof cmd==='string')act(cmd);else cmd()};
    panel.append(b);
  }
  btn.classList.add('active');panel.hidden=false;
  const rect=btn.getBoundingClientRect();
  panel.style.left=Math.min(rect.left,innerWidth-panel.offsetWidth-8)+'px';
  panel.style.top=(rect.bottom+panel.offsetHeight+10>innerHeight?Math.max(8,rect.top-panel.offsetHeight-4):rect.bottom+4)+'px';
}
document.addEventListener('pointerdown',e=>{if(!e.target.closest('#menu,[data-menu]'))hideMenu()});
window.addEventListener('resize',hideMenu);window.addEventListener('blur',hideMenu);
all('[data-menu]').forEach(b=>b.onclick=()=>menu(b));
all('[data-act]').forEach(b=>b.onclick=()=>act(b.dataset.act));
$('theme').onclick=()=>act('theme');
$('layout').onclick=()=>{
  const grid=$('list').classList.toggle('tiles');
  $('layout').innerHTML=icon(grid?'list':'layout-grid');
  $('layout').title=grid?'Vista de lista':'Vista en cuadrícula';
  $('list').querySelector('.selected')?.scrollIntoView({block:'nearest'});
};
$('swap').onclick=()=>changeSize(size().height,size().width);
for(const key of ['width','height']){
  $(key).onchange=()=>changeSize(+$('width').value,+$('height').value);
  $(key).onkeydown=e=>{if(e.key==='Enter')$(key).blur()};
  $(key).onfocus=()=>$(key).select();
}
for(const ext of ['jpg','jpeg'])$(ext).onclick=()=>{prefs.ext=ext;settings()};
$('quality').oninput=()=>{
  size().quality=+$('quality').value;settings(false);schedule();
};
$('quality').onchange=()=>settings();
$('zoom').onpointerdown=()=>remember();
$('zoom').onkeydown=()=>remember();
$('zoom').oninput=()=>zoomTo(+$('zoom').value/100,false);
const scene=$('scene');
scene.onpointerdown=e=>{
  if(e.button!==0||!current||original)return;
  const d=layout();if(!d)return;
  scene.setPointerCapture(e.pointerId);
  drag={...d,px:e.clientX,py:e.clientY,x:current.x,y:current.y,started:false};
};
scene.onpointermove=e=>{
  if(!drag||!current)return;
  if(!drag.started){remember();drag.started=true}
  current.x=drag.x-(e.clientX-drag.px)/drag.w;
  current.y=drag.y-(e.clientY-drag.py)/drag.h;
  current.auto=false;bound(current);update();
};
scene.onlostpointercapture=()=>{drag=null};
let lastZoom=0;
scene.addEventListener('wheel',e=>{
  e.preventDefault();if(!current)return;
  const now=performance.now();
  zoomTo(current.zoom*Math.exp(-clamp(e.deltaY,-120,120)*.0011),!lastZoom||now-lastZoom>350);
  lastZoom=now;
},{passive:false});
window.addEventListener('keydown',e=>{
  if(document.querySelector('dialog[open]'))return;
  if(e.key==='Escape'){hideMenu();showOriginal(false);return}
  if(e.target.matches('input[type=number]'))return;
  const key=e.key.toLowerCase();
  if(e.ctrlKey){
    const a={o:'pick',e:e.shiftKey?'single':'export',z:e.shiftKey?'redo':'undo',y:'redo'}[key];
    if(a){e.preventDefault();hideMenu();act(a)}
    if(['p','s','r','+','-','=','0'].includes(key))e.preventDefault();
    return;
  }
  if(e.target.matches('input[type=range]')&&key.startsWith('arrow'))return;
  if(key==='arrowright'||key==='arrowleft'){
    if(!current)return;
    e.preventDefault();const i=clamp(files.indexOf(current)+(key==='arrowright'?1:-1),0,files.length-1);
    if(current!==files[i])select(files[i]);
    return;
  }
  const a={g:'grid',' ':'original','+':'plus','=':'plus','-':'minus',delete:'remove'}[key];
  if(a){e.preventDefault();if(!e.repeat||a==='minus'||a==='plus')act(a)}
});
settings(false);update(false);send('ready');
