(function(){
  var file=document.getElementById('file'),pick=document.getElementById('pick'),say=document.getElementById('say'),
    track=document.getElementById('track'),bar=document.getElementById('bar'),shot=document.getElementById('shot'),
    img=document.getElementById('img'),label=document.getElementById('label');
  var READABLE=/^image\/(jpeg|png|webp)$/,MAX=30*1024*1024;

  // The booth reads JPEG, PNG and WebP. Anything else the phone can show
  // (HEIC, for one) and very large files are converted here.
  function prepare(f){
    if(READABLE.test(f.type)&&f.size<=MAX)return Promise.resolve(f);
    return new Promise(function(ok,no){
      var url=URL.createObjectURL(f),i=new Image();
      i.onload=function(){
        var s=Math.min(1,4096/Math.max(i.naturalWidth,i.naturalHeight)),c=document.createElement('canvas');
        c.width=Math.round(i.naturalWidth*s);c.height=Math.round(i.naturalHeight*s);
        c.getContext('2d').drawImage(i,0,0,c.width,c.height);
        URL.revokeObjectURL(url);
        c.toBlob(function(b){b?ok(b):no(new Error('__UNREADABLE__'));},__PNG__?'image/png':'image/jpeg',.92);
      };
      i.onerror=function(){URL.revokeObjectURL(url);no(new Error('__UNREADABLE__'));};
      i.src=url;
    });
  }
  function send(b){
    return new Promise(function(ok,no){
      var x=new XMLHttpRequest();
      x.open('POST',location.pathname);
      x.setRequestHeader('Content-Type',b.type||'application/octet-stream');
      x.upload.onprogress=function(e){
        if(!e.lengthComputable)return;
        bar.style.width=Math.round(e.loaded/e.total*100)+'%';
        if(e.loaded===e.total)say.textContent='__WORKING__';
      };
      x.onload=function(){
        if(x.status<300)return ok();
        var m='';try{m=JSON.parse(x.responseText).error;}catch(e){}
        no(new Error(m||'__LOST__'));
      };
      x.onerror=function(){no(new Error('__LOST__'));};
      x.send(b);
    });
  }
  file.addEventListener('change',function(){
    var f=file.files&&file.files[0];
    file.value='';
    if(!f)return;
    pick.classList.add('off');file.disabled=true;
    bar.style.width='0';track.style.display='block';say.textContent='__SENDING__';
    prepare(f).then(function(b){
      if(img.src)URL.revokeObjectURL(img.src);
      img.src=URL.createObjectURL(b);shot.style.display='block';
      return send(b);
    }).then(function(){
      say.textContent='__DONE__';label.textContent='__AGAIN__';pick.classList.add('ghost');
    },function(e){say.textContent=e.message;}).then(function(){
      track.style.display='none';pick.classList.remove('off');file.disabled=false;
    });
  });
})();
