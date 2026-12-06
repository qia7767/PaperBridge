(function(){
 const color=config=>/^#[\da-f]{6}$/i.test(config.capture_line_color||'')?config.capture_line_color:'#3985ff';
 function paint(line,config={}){
  const width=Math.max(1,Math.min(6,Number(config.capture_line_width)||2));const styles={solid:'none',dashed:`${3*width} ${2*width}`,longdash:`${6*width} ${2.5*width}`,dotted:`${0.2*width} ${2*width}`,dashdot:`${4*width} ${2*width} ${0.2*width} ${2*width}`};const style=Object.hasOwn(styles,config.capture_line_style)?config.capture_line_style:'solid';
  line.setAttribute('stroke-width',String(width));line.setAttribute('stroke-dasharray',styles[style]);line.setAttribute('stroke-linecap',style==='dotted'||style==='dashdot'?'round':'butt');
  line.style.stroke=config.capture_line_color?color(config):'';
 }
 window.PaperBridgeBorder={paint,attachEdges(host,config={}){
 host.style.setProperty('--capture-line-color',color(config));
 // Keep raster surfaces narrow while resizing. A full-area transparent SVG can
 // still allocate/repaint a large texture even though it only draws a border.
 for(const edge of ['n','s','w','e']){
  let svg=host.querySelector(':scope > .capture-edge-'+edge);
  if(!svg){svg=document.createElementNS('http://www.w3.org/2000/svg','svg');svg.classList.add('capture-outline','capture-edge','capture-edge-'+edge);svg.setAttribute('aria-hidden','true');const line=document.createElementNS(svg.namespaceURI,'line');line.setAttribute(edge==='n'||edge==='s'?'x2':'y2','100%');svg.append(line);host.prepend(svg);}
  paint(svg.firstElementChild,config);
 }
 },attach(host,config={}){
 host.style.setProperty('--capture-line-color',color(config));
 let svg=host.querySelector(':scope > .capture-outline');if(!svg){svg=document.createElementNS('http://www.w3.org/2000/svg','svg');svg.classList.add('capture-outline');svg.setAttribute('aria-hidden','true');const rect=document.createElementNS(svg.namespaceURI,'rect');rect.setAttribute('width','100%');rect.setAttribute('height','100%');svg.append(rect);host.prepend(svg);}
 paint(svg.firstElementChild,config);
}};
})();
