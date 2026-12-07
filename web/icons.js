// Shared vectors avoid font-baseline differences between icon buttons.
window.PaperBridgeIcons={
 eyedropper:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m14 3 7 7-3 3-7-7zM13 8l-9 9v4h4l9-9M3 22l1-1"/></svg>',
 undo:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 7h10a7 7 0 0 1 0 14M3 7l5-5M3 7l5 5"/></svg>',
 redo:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M21 7H11a7 7 0 0 0 0 14M21 7l-5-5M21 7l-5 5"/></svg>',
 play:'<svg class="ui-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="m8 5 11 7-11 7z"/></svg>',
 pause:'<svg class="ui-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5v14M16 5v14"/></svg>',
 region:'<svg class="ui-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 8V3h5m8 0h5v5M3 16v5h5m8 0h5v-5M8 12h8"/></svg>',
 lock:'<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="5" y="10" width="14" height="11" rx="2"/><path d="M8 10V6a4 4 0 0 1 8 0v4M12 15v3"/></svg>',
 unlock:'<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="5" y="10" width="14" height="11" rx="2"/><path d="M8 10V6a4 4 0 0 1 8 0M12 15v3"/></svg>',
 swap:'<svg class="ui-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16m-4-4 4 4-4 4M20 17H4m4-4-4 4 4 4"/></svg>',
 minus:'<svg class="ui-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12h14"/></svg>',
 plus:'<svg class="ui-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12h14M12 5v14"/></svg>',
 close:'<svg class="ui-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="m6 6 12 12M18 6 6 18"/></svg>',
 check:'<svg class="ui-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="m5 12 4 4L19 6"/></svg>',
 filter:'<svg class="ui-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5h16l-6.5 7.5V19l-3 1v-7.5z"/></svg>',
 refresh:'<svg class="refresh-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M20 11a8 8 0 0 0-13.7-5.6L3 9m0-6v6h6M4 13a8 8 0 0 0 13.7 5.6L21 15m0 6v-6h-6"/></svg>',
 reset:'<svg class="reset-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 4v6h6M3 10a9 9 0 1 1 1 9"/></svg>',
 trash:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 6h16M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7m4-7v7"/></svg>',
 copy:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 4H4v11"/><rect x="8" y="8" width="12" height="13" rx="1.6"/></svg>',
 remember:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 3h12v18l-6-4-6 4z"/><path d="m9 9 2 2 4-4"/></svg>',
 showSource:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12Z"/><circle cx="12" cy="12" r="3"/></svg>',
 hideSource:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9.6 5.3A11 11 0 0 1 12 5c6.5 0 10 7 10 7a18 18 0 0 1-3.2 4M6.2 6.2A20 20 0 0 0 2 12s3.5 7 10 7a11 11 0 0 0 4.4-.9M10 10a3 3 0 0 0 4 4M3 3l18 18"/></svg>'
};
document.querySelectorAll('[data-icon]').forEach(element=>{
 const icon=window.PaperBridgeIcons[element.dataset.icon];
 if(icon)element.innerHTML=icon;
});
window.PaperBridgeDecorateIconButtons=(root=document)=>root.querySelectorAll('[data-leading-icon]').forEach(button=>{
 if(button.querySelector('svg'))return;
 const vector=window.PaperBridgeIcons[button.dataset.leadingIcon];if(!vector)return;
 const template=document.createElement('template');template.innerHTML=vector;button.prepend(template.content);
});
window.PaperBridgeDecorateIconButtons();
