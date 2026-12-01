(function(){
 function paint(line,config={}){
  const width=Math.max(1,Math.min(6,Number(config.capture_line_width)||2));const styles={solid:'none',dashed:`${3*width} ${2*width}`,longdash:`${6*width} ${2.5*width}`,dotted:`${0.2*width} ${2*width}`,dashdot:`${4*width} ${2*width} ${0.2*width} ${2*width}`};const style=Object.hasOwn(styles,config.capture_line_style)?config.capture_line_style:'solid';
  line.setAttribute('stroke-width',String(width));line.setAttribute('stroke-dasharray',styles[style]);line.setAttribute('stroke-linecap',style==='dotted'||style==='dashdot'?'round':'butt');
 }
 window.PaperBridgeBorder={paint,attach(host,config={}){
 let svg=host.querySelector(':scope > .capture-outline');if(!svg){svg=document.createElementNS('http://www.w3.org/2000/svg','svg');svg.classList.add('capture-outline');svg.setAttribute('aria-hidden','true');const rect=document.createElementNS(svg.namespaceURI,'rect');rect.setAttribute('width','100%');rect.setAttribute('height','100%');svg.append(rect);host.prepend(svg);}
 paint(svg.firstElementChild,config);
}};
})();
