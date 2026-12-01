// Shared language/keyword filters for termbases and history. Changes apply on search.
window.PaperBridgeListFilters={create(prefix,{label='搜索词库',onSearch=()=>{}}={}){
 const form=document.createElement('form');form.className='list-filters';
 const icon='<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 4.5 4.5"/></svg>';
 form.innerHTML=`<label>原文<select id="${prefix}-filter-source" aria-label="筛选原文语言"></select></label><label>译文<select id="${prefix}-filter-target" aria-label="筛选译文语言"></select></label><label class="list-keyword">${label}<input id="${prefix}-search" type="search" placeholder="搜索原文、译文或词库" maxlength="200"></label><button id="${prefix}-search-button" class="list-search-button" type="submit" title="搜索" aria-label="搜索">${icon}</button>`;
 const [source,target]=form.querySelectorAll('select'),input=form.querySelector('input');
 for(const s of [source,target]){s.append(new Option('全部语言',''));for(const l of window.PAPERBRIDGE_LANGUAGES||[])s.append(new Option(l.name,l.code));languagePicker(s)}
 let applied={source:'',target:'',query:''};
 form.onsubmit=e=>{e.preventDefault();applied={source:source.value,target:target.value,query:input.value.trim().toLowerCase()};onSearch()};
 return{element:form,value:()=>({...applied}),restore(v={}){source.value=v.source||'';target.value=v.target||'';input.value=v.query||'';applied={source:source.value,target:target.value,query:input.value.trim().toLowerCase()}}};
}};
