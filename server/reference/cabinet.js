// Account-owned cabinet appearance; edit previews commit only after a successful save.
function asBoardSticker(item) {
  return {...item, finish:'sticker', magnet:true,
    sourceId:item.sourceId ?? (assets.some(asset=>asset.id===item.id) ? item.id : undefined)};
}
const cabinetEditor = home ? createCabinetEditor() : null;
function createCabinetEditor() {
  const defaults = {name:'나의 사물함', color:'mint', size:'large'};
  let saved={...defaults}, editing=null;
  const normalize = value => ({
    name:typeof value?.name==='string' ? value.name.trim().slice(0,24)||defaults.name : defaults.name,
    color:safeColors.some(([id])=>id===value?.color) ? value.color : defaults.color,
    size:['compact','large','wide'].includes(value?.size) ? value.size : defaults.size,
  });
  const panel=document.createElement('section'); panel.className='cabinet-settings';
  const heading=document.createElement('h3'); heading.textContent='내 사물함 꾸미기';
  const nameLabel=document.createElement('label'); nameLabel.textContent='이름';
  const name=document.createElement('input'); name.type='text';name.maxLength=24;
  name.setAttribute('aria-label','사물함 이름');nameLabel.append(name);
  const sizeLabel=document.createElement('label'); sizeLabel.textContent='사물함 크기';
  const size=document.createElement('select');size.setAttribute('aria-label','사물함 표시 크기');
  for(const [value,label] of [['compact','기본'],['large','크게'],['wide','더 크게']]) {
    const option=document.createElement('option');option.value=value;option.textContent=label;size.append(option);
  }
  sizeLabel.append(size);
  const colors=document.getElementById('safe-colors');colors.setAttribute('aria-label','사물함 색상');
  panel.append(heading,nameLabel,sizeLabel,colors);elements.editor.prepend(panel);
  const badge=document.createElement('span');badge.className='cabinet-nameplate';
  elements.post.querySelector('.safe-placement-plane').append(badge);
  const status=document.createElement('p');status.className='cabinet-load-status';status.setAttribute('role','status');
  status.textContent='사물함을 불러오고 있어요.';elements.post.append(status);
  elements.post.setAttribute('aria-busy','true');
  function apply(value) {
    applySafeColor(value.color);badge.textContent=value.name;
    elements.post.dataset.cabinetSize=value.size;
    elements.post.setAttribute('aria-label',value.name);
    name.value=value.name;size.value=value.size;
    if(typeof diaryObjectEditor!=='undefined') diaryObjectEditor?.sync();
  }
  name.addEventListener('input',()=>{if(editing){editing.name=name.value;badge.textContent=name.value||defaults.name;}});
  size.addEventListener('change',()=>{if(editing){editing.size=size.value;apply(editing);}});
  apply(saved);
  return {
    load(value){saved=normalize(value);apply(saved);},
    start(){editing={...saved};apply(editing);},
    setColor(color){if(editing){editing.color=color;apply(editing);}},
    snapshot(){return normalize(editing??saved);},
    commit(){saved=normalize(editing??saved);editing=null;apply(saved);},
    cancel(){editing=null;apply(saved);},
    ready(failed){
      document.documentElement.setAttribute('data-gm-cabinet-entry',failed?'error':'ready');
      elements.post.setAttribute('aria-busy','false');
      if(failed) status.textContent='사물함을 불러오지 못했어요. 다시 열어 주세요.';
      else status.remove();
    },
  };
}
