// One bounded timing summary after each gesture; never perform IPC per frame.
window.PaperBridgeInteractionTiming=function(kind){
 const start=performance.now();let lastFrame=start,lastMove=start,frames=0,moves=0,maxGap=0,resume=null,ended=false;const delays=[];
 return{
  point(event){const now=performance.now();if(moves===0||now-lastMove>=80)resume=Number.isFinite(event.timeStamp)&&Math.abs(now-event.timeStamp)<60000?event.timeStamp:now;lastMove=now;moves++},
  frame(now,painted=false){const tick=performance.now();frames++;maxGap=Math.max(maxGap,tick-lastFrame);lastFrame=tick;if(painted&&resume!==null){if(delays.length===8)delays.shift();delays.push(Math.max(0,tick-resume));resume=null}},
  end(){if(ended)return;ended=true;window.__TAURI__.core.invoke('interaction_timing',{sample:{kind,duration_ms:performance.now()-start,frames,moves,max_frame_gap_ms:maxGap,resume_to_paint_ms:delays}}).catch(()=>{})}
 };
};
