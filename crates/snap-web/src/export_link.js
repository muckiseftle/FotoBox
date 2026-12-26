(function(){
  var MAX_SHARE=30;
  var pick=document.getElementById('pick'),bar=document.getElementById('bar'),
      count=document.getElementById('count'),fotos=document.getElementById('fotos'),
      zip=document.getElementById('zip'),share=document.getElementById('share'),
      tiles=[].slice.call(document.querySelectorAll('.grid a')),on=false,files=null,run=0;
  function chosen(){return tiles.filter(function(a){return a.getAttribute('aria-pressed')==='true';});}
  // Saving straight into the photo library needs the share sheet with files.
  var canShare=false;
  try{canShare=!!navigator.canShare&&navigator.canShare({files:[new File(['x'],'x.jpg',{type:'image/jpeg'})]});}catch(e){}
  function update(){
    var c=chosen();
    run++;files=null;
    share.textContent='__SAVE__';share.disabled=false;
    bar.style.display=on?'flex':'none';
    document.body.classList.toggle('picking',on);
    pick.textContent=on?'__CANCEL__':'__SELECT__';
    count.textContent=c.length===0?'__NONE__':c.length===1?'__ONE__':'__MANY__'.replace('#',c.length);
    fotos.value=c.map(function(a){return a.getAttribute('data-t');}).join(',');
    zip.disabled=c.length===0;
    share.hidden=!canShare||c.length===0||c.length>MAX_SHARE;
  }
  pick.addEventListener('click',function(){
    on=!on;
    tiles.forEach(function(a){if(on)a.setAttribute('aria-pressed','false');else a.removeAttribute('aria-pressed');});
    update();
  });
  tiles.forEach(function(a){a.addEventListener('click',function(e){
    if(!on)return;
    e.preventDefault();
    a.setAttribute('aria-pressed',a.getAttribute('aria-pressed')==='true'?'false':'true');
    update();
  });});
  // First tap loads the photos, then the share sheet opens – iOS wants a
  // fresh tap when loading took too long, so the button turns into "save now".
  function send(){
    navigator.share({files:files}).then(function(){pick.click();}).catch(function(e){
      if(e&&e.name==='AbortError')return;
      share.disabled=false;share.textContent='__READY__';
    });
  }
  share.addEventListener('click',async function(){
    if(files){send();return;}
    var mine=++run,c=chosen(),list=[];
    share.disabled=true;
    try{
      for(var i=0;i<c.length;i++){
        share.textContent='__LOADING__'.replace('#',(i+1)+'/'+c.length);
        var t=c[i].getAttribute('data-t'),r=await fetch('/p/'+t);
        if(!r.ok)throw new Error('http');
        var b=await r.blob();
        if(mine!==run)return;
        list.push(new File([b],'snapstation-'+t.slice(0,8)+'.jpg',{type:'image/jpeg'}));
      }
      files=list;send();
    }catch(e){if(mine===run){share.disabled=false;share.textContent='__SAVE__';}}
  });
  update();
})();
